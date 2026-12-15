use super::{
    stats::{Compaction, Statistics},
    time,
    windows::{self, Turn},
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct EditContext {
    pub at_call: bool,
    pub position: usize,
    pub timestamp: Option<String>,
    pub model: Option<String>,
    pub tool: Option<String>,
    pub turn: Option<u64>,
    pub context_tokens: Option<u64>,
    pub skills: Vec<String>,
    pub compactions: usize,
}

#[derive(Debug, Default)]
struct Running {
    id: Option<String>,
    start: Option<String>,
    segment: usize,
    turn: Turn,
    skills: BTreeSet<String>,
    missing_usage: bool,
    has_cumulative: bool,
}

#[derive(Debug, Default)]
pub(super) struct Timeline {
    current: Option<Running>,
    segments: Vec<Vec<Turn>>,
    pending: BTreeMap<String, (EditContext, Option<usize>)>,
    last_total: Option<(u64, u64)>,
    pub context_tokens: Option<u64>,
}

impl Timeline {
    pub(super) fn skill(&mut self, name: &str) {
        if let Some(active) = &mut self.current {
            active.skills.insert(name.to_owned());
        }
    }

    pub(super) fn usage(&mut self, input: Option<u64>, output: Option<u64>) {
        if let Some(active) = &mut self.current {
            let count = input.zip(output).and_then(|(i, o)| i.checked_add(o));
            active.turn.tokens = count.and_then(|n| active.turn.tokens.unwrap_or(0).checked_add(n));
            active.missing_usage |= active.turn.tokens.is_none();
        }
    }

    // Un cumul de session n'est utilisable que par différence entre deux relevés.
    pub(super) fn cumulative(&mut self, input: Option<u64>, output: Option<u64>) {
        let total = input.zip(output);
        if let Some(active) = &mut self.current {
            active.has_cumulative = true;
            let delta = total
                .zip(self.last_total)
                .and_then(|((i, o), (prev_i, prev_o))| {
                    i.checked_sub(prev_i)?.checked_add(o.checked_sub(prev_o)?)
                });
            active.turn.tokens = delta.and_then(|n| active.turn.tokens.unwrap_or(0).checked_add(n));
            active.missing_usage |= active.turn.tokens.is_none();
        }
        self.last_total = total;
    }

    pub(super) fn compare(&self, compactions: &mut [Compaction]) {
        for (marker, pair) in compactions.iter_mut().zip(self.segments.windows(2)) {
            if marker.status == "Terminé" {
                marker.periods = windows::compare(&pair[0], &pair[1]);
            }
        }
    }

    pub(super) fn cut(&mut self) {
        self.context_tokens = None;
        self.last_total = None;
        if let Some(active) = &mut self.current {
            active.skills.clear();
        }
    }
}

impl Statistics {
    pub(super) fn begin_turn(&mut self, id: Option<&str>, stamp: Option<&str>) {
        let previous = self.turns;
        self.turn(id);
        if previous == self.turns {
            return;
        }
        if self.timeline.current.is_some() {
            self.timeline.last_total = None;
        }
        self.timeline.current = Some(Running {
            id: id.map(str::to_owned),
            start: stamp.and_then(time::iso_utc),
            segment: self.compactions.len(),
            turn: Turn {
                number: self.turns.value.unwrap(),
                ..Turn::default()
            },
            ..Running::default()
        });
    }

    pub(super) fn end_turn(&mut self, id: Option<&str>, stamp: Option<&str>) {
        let Some(mut active) = self.timeline.current.take() else {
            return;
        };
        // Ne pas attribuer au tour suivant la consommation d’un tour sans relevé.
        if !active.has_cumulative {
            self.timeline.last_total = None;
        }
        if active.segment != self.compactions.len()
            || id.zip(active.id.as_deref()).is_some_and(|(a, b)| a != b)
            || self
                .compactions
                .last()
                .is_some_and(|c| c.status == "Fin inconnue")
        {
            return;
        }
        active.turn.elapsed_ms = active
            .start
            .as_deref()
            .zip(stamp)
            .and_then(|(a, b)| time::elapsed_ms(a, b));
        if active.missing_usage {
            active.turn.tokens = None;
        }
        self.timeline
            .segments
            .resize_with(active.segment + 1, Vec::new);
        self.timeline.segments[active.segment].push(active.turn);
    }

    fn snapshot(&self, tool: Option<&str>, stamp: Option<&str>, at_call: bool) -> EditContext {
        let active = self.timeline.current.as_ref();
        EditContext {
            at_call,
            position: self.records,
            timestamp: stamp.and_then(time::iso_utc),
            model: self.model.clone(),
            tool: tool.map(str::to_owned),
            turn: active.map(|a| a.turn.number),
            context_tokens: self.timeline.context_tokens,
            skills: active
                .into_iter()
                .flat_map(|a| a.skills.iter().cloned())
                .collect(),
            compactions: self.compactions.len(),
        }
    }

    pub(super) fn copilot_call(
        &mut self,
        id: Option<&str>,
        name: Option<&str>,
        stamp: Option<&str>,
    ) {
        self.tool(id, name, stamp, true, None);
        // Un outil personnalisé peut signaler ses fichiers seulement à la fin.
        if let Some(id) = id
            && !self.timeline.pending.contains_key(id)
        {
            self.timeline
                .pending
                .insert(id.into(), (self.snapshot(name, stamp, true), None));
        }
    }

    pub(super) fn discard_call(&mut self, id: &str) {
        self.timeline.pending.remove(id);
    }

    pub(super) fn tool(
        &mut self,
        id: Option<&str>,
        name: Option<&str>,
        stamp: Option<&str>,
        started: bool,
        failed: Option<bool>,
    ) {
        let new = id.is_none_or(|key| !self.outcomes.contains_key(key));
        self.call(id, failed);
        if new {
            let edit = matches!(
                name,
                Some(
                    "apply_patch"
                        | "edit"
                        | "create"
                        | "write_file"
                        | "edit_file"
                        | "multi_edit"
                        | "Edit"
                        | "Write"
                        | "MultiEdit"
                        | "NotebookEdit"
                        | "write_to_file"
                        | "replace_file_content"
                        | "multi_replace_file_content"
                )
            );
            let index = self.timeline.current.as_mut().and_then(|active| {
                active.turn.tools.push(name.map(str::to_owned));
                if !edit {
                    return None;
                }
                let index = active.turn.edits.len();
                active.turn.edits.push(failed.filter(|f| *f).map(|_| false));
                Some(index)
            });
            if edit && let Some(id) = id {
                self.timeline
                    .pending
                    .insert(id.into(), (self.snapshot(name, stamp, started), index));
            }
        }
        if failed == Some(true)
            && let Some(id) = id
        {
            self.timeline.mark_edit(id, false);
        }
    }

    pub(super) fn edit_context(
        &mut self,
        id: Option<&str>,
        tool: Option<&str>,
        stamp: Option<&str>,
    ) -> EditContext {
        if let Some(id) = id {
            // Un échec partiel peut tout de même produire un diff.
            if self.outcomes.get(id) != Some(&Some(true)) {
                self.timeline.mark_edit(id, true);
            }
            if let Some((ctx, _)) = self.timeline.pending.remove(id) {
                return ctx;
            }
        }
        self.snapshot(tool, stamp, false)
    }
}

impl Timeline {
    fn mark_edit(&mut self, id: &str, success: bool) {
        if let Some(active) = &mut self.current
            && let Some((ctx, Some(index))) = self.pending.get(id)
            && Some(active.turn.number) == ctx.turn
        {
            active.turn.edits[*index] = Some(success);
        }
    }
}

impl Compaction {
    pub(super) fn read_volumes(&mut self, fields: &serde_json::Value) {
        self.before = fields["preCompactionTokens"]
            .as_u64()
            .or_else(|| fields["pre_compaction_tokens"].as_u64());
        self.after = fields["postCompactionTokens"]
            .as_u64()
            .or_else(|| fields["post_compaction_tokens"].as_u64());
        self.removed = fields["messagesRemoved"]
            .as_u64()
            .or_else(|| fields["messages_removed"].as_u64());
        // Une référence à une règle explicitement perdue est exploitable sans son texte.
        self.lost_rules = fields
            .get("lostInstructionRefs")
            .or_else(|| fields.get("lost_instruction_refs"))
            .and_then(|v| v.as_array())
            .into_iter()
            .flatten()
            .filter(|item| item["file"] == "AGENTS.md")
            .filter_map(|item| item["line"].as_u64().filter(|n| *n > 0))
            .collect();
    }

    pub(crate) fn reduction(&self) -> Option<f64> {
        if self.status != "Terminé" {
            return None;
        }
        let before = self.before.filter(|n| *n != 0)?;
        let after = self.after?;
        Some((before as f64 - after as f64) / before as f64 * 100.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::imports::{Harness, Session, Sources};
    use serde_json::json;

    fn fixture(harness: Harness) -> Session {
        let sources = Sources::parse(
            [
                "--copilot",
                "tests/fixtures/analysis",
                "--codex",
                "tests/fixtures/analysis",
            ]
            .into_iter()
            .map(String::from),
        )
        .unwrap();
        let mut library = sources.load(harness);
        assert!(library.warnings.is_empty());
        assert_eq!(library.sessions.len(), 1);
        library.sessions.remove(0)
    }

    #[test]
    fn copilot_edits_keep_their_own_call_context_in_each_thread() {
        let root = fixture(Harness::Copilot);
        let first = &root.changes[0].context;
        assert!(first.at_call);
        assert_eq!(
            (first.position, first.turn, first.context_tokens),
            (7, Some(1), Some(9800))
        );
        assert_eq!(first.model.as_deref(), Some("modele-a"));
        assert_eq!(first.skills, ["revision"]);
        let next = &root.changes[1].context;
        assert_eq!(next.model.as_deref(), Some("modele-b"));
        assert_eq!(
            (next.turn, next.compactions, next.context_tokens),
            (Some(2), 1, Some(6000))
        );
        assert!(next.skills.is_empty());
        let child = &root.agents[0].changes[0].context;
        assert_eq!(child.model.as_deref(), Some("modele-c"));
        assert_eq!(
            (child.turn, child.compactions, child.context_tokens),
            (Some(1), 0, None)
        );
        assert!(child.skills.is_empty());
    }

    #[test]
    fn distinguishes_token_reduction_from_activity_and_terminal_compaction() {
        let stats = fixture(Harness::Copilot).stats;
        let markers = &stats.compactions;
        assert_eq!(markers.len(), 2);
        assert_eq!(markers[0].reduction(), Some(40.));
        assert_eq!(markers[0].removed, Some(5));
        assert!(markers[0].lost_rules.is_empty());
        let [a, b] = markers[0].periods.as_ref().unwrap();
        assert_eq!((a.first, a.last, b.first, b.last), (1, 1, 2, 2));
        assert_eq!((a.elapsed_ms, b.elapsed_ms), (Some(10000), Some(6000)));
        assert_eq!((a.tokens, b.tokens), (Some(1100), Some(950)));
        assert_eq!((a.repeats, b.repeats), (Some(1), Some(0)));
        assert_eq!((a.attempts, b.attempts), (Some(2), Some(1)));
        assert!(markers[1].periods.is_none());
        assert!(markers[1].reduction().is_none());
        let costs = stats.costs;
        assert_eq!(costs.skills.tokens.value, Some(18));
        assert_eq!(costs.compact.tokens.value, Some(140));
        assert!(costs.compact.tokens.partial);
        assert_eq!(
            (costs.outputs.count, costs.outputs.tokens.value),
            (3, Some(50))
        );
        assert_eq!(
            (costs.rtk.value, costs.billed.value),
            (Some(70), Some(1750))
        );
    }

    #[test]
    fn codex_uses_deltas_and_identifies_an_edit_without_a_start() {
        let root = fixture(Harness::Codex);
        assert!(root.changes[0].context.at_call);
        let last = &root.changes[1].context;
        assert!(!last.at_call);
        assert_eq!(last.turn, Some(2));
        assert_eq!(last.context_tokens, Some(3000));
        let marker = &root.stats.compactions[0];
        let [a, b] = marker.periods.as_ref().unwrap();
        assert_eq!((a.tokens, b.tokens), (Some(1600), Some(1000)));
        assert_eq!((a.attempts, b.attempts), (Some(1), Some(1)));
        assert_eq!(root.stats.costs.compact.tokens.value, Some(115));
        assert_eq!(root.stats.costs.billed.value, None);
    }

    #[test]
    fn no_percent_on_zero_failure_or_missing_data_and_only_explicit_lost_rules() {
        let mut stats = Statistics::default();
        stats.compact(None);
        let marker = &mut stats.compactions[0];
        marker.read_volumes(&json!({"preCompactionTokens":0,"postCompactionTokens":3,"lostInstructionRefs":[{"file":"AGENTS.md","line":12},{"file":"other","line":8},{"file":"AGENTS.md","line":0}]}));
        assert_eq!(marker.lost_rules, [12]);
        assert_eq!(marker.reduction(), None);
        marker.before = Some(2);
        assert_eq!(marker.reduction(), Some(-50.));
        marker.status = "Échec".into();
        assert_eq!(marker.reduction(), None);
    }

    #[test]
    fn excludes_straddling_turns_and_never_looks_past_another_marker() {
        let mut s = Statistics::default();
        s.begin_turn(None, None);
        s.usage(Some(1), Some(2));
        s.end_turn(None, None);
        s.begin_turn(None, None);
        s.usage(Some(1), Some(2));
        s.compact(None);
        s.end_turn(None, None);
        s.compact(None);
        s.begin_turn(None, None);
        s.usage(Some(1), Some(2));
        s.end_turn(None, None);
        s.prepare(&mut []);
        s.finish("");
        assert!(s.compactions.iter().all(|m| m.periods.is_none()));
    }

    #[test]
    fn a_missing_reading_or_a_counter_reset_breaks_the_cumulative_delta() {
        let mut stats = Statistics::default();
        stats.timeline.cumulative(Some(10), Some(8));
        stats.begin_turn(None, None);
        stats.end_turn(None, None);
        stats.begin_turn(None, None);
        stats.timeline.cumulative(Some(100), Some(80));
        stats.end_turn(None, None);
        stats.begin_turn(None, None);
        stats.timeline.cumulative(Some(200), Some(1));
        stats.end_turn(None, None);
        assert!(
            stats.timeline.segments[0]
                .iter()
                .all(|t| t.tokens.is_none())
        );
    }

    #[test]
    fn an_interleaved_custom_tool_preserves_its_own_model_and_skill_list() {
        let mut reader = crate::imports::copilot::Reader::default();
        for event in [
            json!({"type":"session.start","data":{"sessionId":"a","selectedModel":"m1"}}),
            json!({"type":"assistant.turn_start","data":{"turnId":"t"}}),
            json!({"type":"tool.execution_start","data":{"toolCallId":"a","toolName":"format"}}),
            json!({"type":"session.model_change","data":{"newModel":"m2"}}),
            json!({"type":"skill.invoked","data":{"name":"revision"}}),
            json!({"type":"tool.execution_start","data":{"toolCallId":"b","toolName":"edit"}}),
            json!({"type":"tool.execution_complete","data":{"toolCallId":"b","success":false,"fileEdits":[{"path":"b.txt"}]}}),
            json!({"type":"tool.execution_complete","data":{"toolCallId":"a","success":true,"fileEdits":[{"path":"a.txt"}]}}),
        ] {
            reader.push(&event, Default::default());
        }
        let root = reader.finish().unwrap();
        let partial = &root.changes[0].context;
        assert!(partial.at_call);
        assert_eq!(partial.skills, ["revision"]);
        let earlier = &root.changes[1].context;
        assert!(earlier.at_call);
        assert_eq!(earlier.model.as_deref(), Some("m1"));
        assert_eq!(earlier.tool.as_deref(), Some("format"));
        assert!(earlier.skills.is_empty());
    }

    #[test]
    fn incomplete_sources_and_unanchored_counters_give_no_invented_delta() {
        for incomplete in [false, true] {
            let mut s = Statistics::default();
            s.incomplete = incomplete;
            for turn in 1..=2 {
                if turn == 2 {
                    s.compact(None);
                }
                s.begin_turn(None, Some("2026-12-10T09:00:00Z"));
                s.timeline.cumulative(Some(100 * turn), Some(20));
                s.end_turn(None, Some("2026-12-10T09:00:01Z"));
            }
            s.prepare(&mut []);
            s.finish("");
            let periods = &s.compactions[0].periods;
            if incomplete {
                assert!(periods.is_none());
            } else {
                assert!(periods.as_ref().unwrap().iter().all(|p| p.tokens.is_none()));
            }
        }
    }
}
