use super::{Change, costs::Costs, diff_stats, time, timeline::Timeline, windows::Period};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Metric {
    pub value: Option<u64>,
    pub partial: bool,
}

impl Metric {
    pub(super) fn new(value: u64, partial: bool) -> Self {
        Self {
            value: Some(value),
            partial,
        }
    }

    pub(super) fn add(&mut self, n: u64) {
        if let Some(sum) = self.value.unwrap_or(0).checked_add(n) {
            self.value = Some(sum);
        } else {
            self.partial = true;
        }
    }
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct Compaction {
    pub position: usize,
    pub timestamp: Option<String>,
    pub model: Option<String>,
    pub status: String,
    pub before: Option<u64>,
    pub after: Option<u64>,
    pub removed: Option<u64>,
    pub lost_rules: Vec<u64>,
    pub periods: Option<[Period; 2]>,
}

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct Statistics {
    pub costs: Costs,
    #[serde(skip)]
    pub(super) timeline: Timeline,
    pub duration: Metric,
    pub turns: Metric,
    pub input: Metric,
    pub output: Metric,
    pub calls: Metric,
    pub errors: Metric,
    pub(super) cached_input: Metric,
    pub(super) cache_input: Metric,
    failure_counts: Option<(u64, u64)>,
    pub compactions: Vec<Compaction>,
    compactions_partial: bool,
    pub files: [Metric; 3],
    pub incomplete: bool,
    pub ambiguous_usage: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    before_shutdown: Option<[Metric; 2]>,
    pub(super) records: usize,
    first: Option<String>,
    #[serde(skip)]
    pub(super) model: Option<String>,
    #[serde(skip)]
    turn_ids: BTreeSet<String>,
    // Les appels Copilot peuvent également figurer dans un export.
    pub(super) outcomes: BTreeMap<String, Option<bool>>,
    #[serde(skip)]
    agent_totals: [Metric; 2],
}

impl Statistics {
    pub(super) fn first_observation(&self) -> Option<&str> {
        self.first.as_deref()
    }

    pub(crate) fn failure_ratio(&self) -> Option<(u64, u64)> {
        if self.outcomes.is_empty() {
            return self
                .failure_counts
                .filter(|_| !self.incomplete && !self.calls.partial);
        }
        if self.incomplete || self.calls.partial || self.calls.value? != self.outcomes.len() as u64
        {
            return None;
        }
        let mut failed = 0;
        for outcome in self.outcomes.values() {
            failed += u64::from((*outcome)?);
        }
        let total = self.outcomes.len() as u64;
        (total > 0).then_some((failed, total))
    }

    pub(crate) fn cache_ratio(&self) -> Option<(u64, u64)> {
        if self.incomplete
            || self.ambiguous_usage
            || self.cached_input.partial
            || self.cache_input.partial
            || self.input.partial
        {
            return None;
        }
        let cached = self.cached_input.value?;
        let input = self.cache_input.value?;
        (input > 0 && cached <= input && self.input.value == Some(input)).then_some((cached, input))
    }

    pub(super) fn cache_usage(
        &mut self,
        input: Option<u64>,
        cached: Option<u64>,
        cumulative: bool,
    ) {
        let cached = cached.filter(|n| input.is_some_and(|total| *n <= total));
        for (metric, value) in [
            (&mut self.cache_input, input),
            (&mut self.cached_input, cached),
        ] {
            if cumulative {
                metric.value = value;
                metric.partial = value.is_none();
            } else if let Some(value) = value {
                metric.add(value);
            } else {
                metric.partial = true;
            }
        }
    }

    pub(crate) fn consumed_tokens(&self) -> Metric {
        match (self.input.value, self.output.value) {
            (Some(input), Some(output)) => Metric {
                value: input.checked_add(output),
                partial: self.incomplete || self.input.partial || self.output.partial,
            },
            (Some(value), None) | (None, Some(value)) => Metric::new(value, true),
            (None, None) => Metric::default(),
        }
    }

    pub(super) fn observe_time(&mut self, at: &str) {
        if !at.is_empty() && self.first.as_deref().is_none_or(|first| at < first) {
            self.first = Some(at.into());
        }
    }

    pub(super) fn record(&mut self, model: Option<&str>) {
        self.records += 1;
        if let Some(model) = model {
            self.model = Some(model.into());
        }
    }

    pub(super) fn turn(&mut self, id: Option<&str>) {
        if id.is_none_or(|id| self.turn_ids.insert(id.into())) {
            self.turns.add(1);
        }
    }

    pub(super) fn call(&mut self, id: Option<&str>, failed: Option<bool>) {
        let mut previous = None;
        if let Some(id) = id {
            use std::collections::btree_map::Entry;
            match self.outcomes.entry(id.into()) {
                Entry::Vacant(slot) => {
                    slot.insert(failed);
                    self.calls.add(1);
                }
                Entry::Occupied(mut slot) => {
                    previous = *slot.get();
                    if previous.is_none() || failed == Some(true) {
                        slot.insert(failed);
                    }
                }
            }
        } else {
            self.calls.add(1);
            self.errors.partial |= failed.is_none();
        }
        if let Some(failed) = failed
            && previous != Some(true)
        {
            self.errors.add(u64::from(failed));
        }
    }

    pub(super) fn error(&mut self) {
        self.errors.add(1);
    }

    pub(super) fn usage(&mut self, input: Option<u64>, output: Option<u64>) {
        self.restore_own_usage();
        self.ambiguous_usage = false;
        self.timeline.usage(input, output);
        for (total, delta) in [(&mut self.input, input), (&mut self.output, output)] {
            if let Some(value) = delta {
                total.add(value);
            } else {
                total.partial = true;
            }
        }
    }

    pub(super) fn shutdown_usage(&mut self, input: Option<u64>, output: Option<u64>) {
        self.before_shutdown
            .get_or_insert([self.input, self.output]);
        self.total_usage(input, output);
    }

    // Un dernier événement ou un export peut révéler des enfants après le
    // bilan de session. Ne garder alors que les relevés attribuables au fil.
    pub(super) fn restore_own_usage(&mut self) {
        if let Some([input, output]) = self.before_shutdown.take() {
            self.input = input;
            self.output = output;
            self.ambiguous_usage = input.value.is_none() && output.value.is_none();
        }
    }

    pub(super) fn agent_usage(&mut self, input: Option<u64>, output: Option<u64>) {
        for (total, delta) in self.agent_totals.iter_mut().zip([input, output]) {
            if let Some(value) = delta {
                total.add(value);
            } else {
                total.partial = true;
            }
        }
    }

    pub(super) fn resolve_usage(&mut self, has_children: bool) {
        // Avec des descendants, seuls les chats rattachés au fil isolent
        // sa consommation. Le total d’invocation peut les inclure.
        if has_children {
            self.ambiguous_usage = self.input.value.is_none()
                && self.output.value.is_none()
                && self.agent_totals.iter().any(|m| m.value.is_some());
            return;
        }
        // Les totaux d’invocation couvrent déjà les requêtes chat.
        for (metric, total) in [&mut self.input, &mut self.output]
            .into_iter()
            .zip(self.agent_totals)
        {
            if total.value.is_some() && (!total.partial || metric.value.is_none()) {
                *metric = total;
            }
        }
    }

    pub(super) fn total_usage(&mut self, input: Option<u64>, output: Option<u64>) {
        for (total, value) in [(&mut self.input, input), (&mut self.output, output)] {
            if let Some(value) = value {
                *total = Metric::new(value, false);
            } else {
                total.partial = true;
            }
        }
    }

    pub(super) fn compact(&mut self, timestamp: Option<&str>) {
        self.timeline.cut();
        self.compactions.push(Compaction {
            position: self.records,
            timestamp: timestamp.and_then(time::iso_utc),
            model: self.model.clone(),
            status: "Terminé".into(),
            before: None,
            after: None,
            removed: None,
            lost_rules: Vec::new(),
            periods: None,
        });
    }

    pub(super) fn include_start(&mut self, other: &Self) {
        if let Some(first) = &other.first {
            self.observe_time(first);
        }
    }

    // Un span ne prouve pas qu’il s’agit d’une opération supplémentaire. Sans clé
    // commune, conserver une source par mesure et signaler la couverture incertaine.
    pub(super) fn supplement(&mut self, spans: Self) {
        self.failure_counts = None;
        self.cache_input.partial = true;
        self.include_start(&spans);
        self.ambiguous_usage |=
            spans.ambiguous_usage && self.input.value.is_none() && self.output.value.is_none();
        self.costs.supplement(spans.costs);
        if self.turns.value.is_none() && spans.turns.value.is_some() {
            self.turns = spans.turns;
            self.turns.partial = true;
        }
        for (native, exported) in [
            (&mut self.input, spans.input),
            (&mut self.output, spans.output),
        ] {
            if native.value.is_none() {
                *native = exported;
                native.partial |= spans.incomplete;
            } else if exported.value.is_some() && native.value != exported.value {
                native.partial = true;
            }
        }
        if self.calls.value.is_none() {
            self.calls = spans.calls;
            self.calls.partial |= spans.incomplete;
            if self.errors.value.is_none() {
                self.errors = spans.errors;
            } else if spans.errors.value.is_some() {
                self.errors.partial = true;
            }
            self.outcomes = spans.outcomes;
        } else {
            if spans.incomplete || spans.calls.value.unwrap_or(0) > spans.outcomes.len() as u64 {
                self.calls.partial = true;
                self.errors.partial = true;
            }
            let unidentified = self.calls.value.unwrap_or(0) > self.outcomes.len() as u64;
            for (id, failed) in spans.outcomes {
                if unidentified && !self.outcomes.contains_key(&id) {
                    self.calls.partial = true;
                    self.errors.partial = true;
                } else {
                    self.call(Some(&id), failed);
                }
            }
        }
        if self.compactions.is_empty() {
            self.compactions = spans.compactions;
            self.compactions_partial = spans.incomplete;
        } else if !spans.compactions.is_empty() && spans.compactions.len() != self.compactions.len()
        {
            self.compactions_partial = true;
        }
    }

    // Les diffs et les tours détaillés ne sont disponibles qu'à la lecture du journal.
    pub(super) fn prepare(&mut self, changes: &mut [Change]) {
        if !self.incomplete {
            self.timeline.compare(&mut self.compactions);
        }
        self.timeline = Timeline::default();
        self.files = diff_stats::totals(changes);
        for change in changes {
            change.paths = Vec::new();
        }
        self.turn_ids.clear();
        self.model = None;
    }

    pub(super) fn finish_calls(&mut self) {
        self.costs.finish(self.incomplete);
        self.errors.partial |= self.outcomes.values().any(Option::is_none);
        self.failure_counts = self.failure_ratio();
        self.outcomes.clear();
    }

    pub(super) fn finish(&mut self, last: &str) {
        self.finish_calls();
        if let Some(first) = &self.first
            && first != last
            && let Some(ms) = time::elapsed_ms(first, last)
        {
            self.duration = Metric::new(ms, false);
        }
    }

    pub(crate) fn measures(&self) -> [Metric; 10] {
        let [files, added, removed] = self.files;
        let compact = if self.compactions.is_empty() {
            Metric::default()
        } else {
            Metric::new(
                self.compactions.len() as u64,
                self.compactions_partial
                    || self.compactions.iter().any(|c| c.status == "Fin inconnue"),
            )
        };
        let mut measures = [
            self.duration,
            self.turns,
            self.input,
            self.output,
            self.calls,
            self.errors,
            compact,
            files,
            added,
            removed,
        ];
        for metric in &mut measures {
            metric.partial |= self.incomplete;
        }
        measures
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::imports::{Harness, Sources, copilot, otel};
    use serde_json::json;

    #[test]
    fn parent_duration_stops_at_its_last_event_even_when_the_child_finishes_later() {
        let sources = Sources::parse(
            [
                "--codex",
                "tests/fixtures/statistics",
                "--copilot",
                "tests/fixtures/statistics",
            ]
            .into_iter()
            .map(String::from),
        )
        .unwrap();
        let library = sources.clone().load(Harness::Codex);
        let root = &library.sessions[0];
        assert_eq!(
            root.stats.measures().map(|m| m.value.unwrap()),
            [40000, 2, 1200, 120, 2, 0, 2, 1, 2, 1]
        );
        assert!(root.stats.measures().iter().all(|m| !m.partial));
        assert!(root.activity_at().starts_with("2026-12-10T15:00:46"));
        assert_eq!(root.stats.compactions[0].model.as_deref(), Some("modele-a"));
        assert_eq!(root.stats.compactions[1].model.as_deref(), Some("modele-b"));
        let agent = &root.agents[0].stats;
        assert_eq!(agent.duration.value, Some(11000));
        assert_eq!(agent.compactions.len(), 1);
        assert_eq!(agent.compactions[0].model.as_deref(), Some("modele-c"));
        assert_eq!(agent.input.value, Some(250));
        assert_eq!(agent.files, [Metric::default(); 3]);
        let copilot = sources.load(Harness::Copilot);
        let stats = &copilot.sessions[0].stats;
        assert_eq!(
            stats.measures().map(|m| m.value.unwrap()),
            [30000, 2, 900, 150, 3, 1, 1, 1, 1, 1]
        );
        assert_eq!(stats.compactions[0].position, 10);
    }

    #[test]
    fn mixed_exports_deduplicate_spans_calls_failures_and_usage() {
        let mut reader = copilot::Reader::default();
        for event in [
            json!({"type":"session.start","data":{"sessionId":"a"}}),
            json!({"type":"assistant.usage","data":{"inputTokens":12}}),
            json!({"type":"tool.execution_start","data":{"toolCallId":"c","toolName":"read"}}),
            json!({"type":"tool.execution_complete","data":{"toolCallId":"c","success":false}}),
        ] {
            reader.push(&event, Default::default());
        }
        let mut root = reader.finish().unwrap();
        let mut exports = otel::Reader::default();
        for _ in 0..2 {
            for span in [
                json!({"traceId":"t","spanId":"s1","name":"execute_tool","attributes":{"gen_ai.tool.call.id":"c"},"status":{"code":2}}),
                json!({"traceId":"t","spanId":"s2","name":"execute_tool","attributes":{"gen_ai.tool.call.id":"d"},"status":{"code":1}}),
                json!({"traceId":"t","spanId":"s3","name":"chat","attributes":[
                    {"key":"gen_ai.usage.input_tokens","value":{"intValue":"12"}},
                    {"key":"gen_ai.usage.output_tokens","value":{"intValue":"4"}}
                ]}),
                json!({"traceId":"t","spanId":"s4","name":"invoke_agent","attributes":{"gen_ai.conversation.id":"a","gen_ai.usage.input_tokens":12,"gen_ai.usage.output_tokens":4}}),
            ] {
                exports.push(&span);
            }
        }
        let spans = exports.finish().remove(0);
        assert_eq!(spans.stats.output, Metric::new(4, false));
        root.merge(spans);
        root.finish_statistics();
        assert_eq!(root.stats.input, Metric::new(12, false));
        assert_eq!(root.stats.output, Metric::new(4, false));
        assert_eq!(root.stats.calls, Metric::new(2, false));
        assert_eq!(root.stats.errors, Metric::new(1, false));
    }

    #[test]
    fn unknown_overlap_and_missing_diffs_are_partial() {
        let sources = Sources::parse(
            [
                "--copilot",
                "tests/fixtures/copilot",
                "--otel",
                "tests/fixtures/copilot/otel.jsonl",
                "--copilot",
                "tests/fixtures/copilot/events.jsonl",
            ]
            .into_iter()
            .map(String::from),
        )
        .unwrap();
        let library = sources.load(Harness::Copilot);
        let stats = &library.sessions[0].stats;
        assert_eq!(stats.calls, Metric::new(3, true));
        assert_eq!(
            stats.files,
            [
                Metric::new(2, false),
                Metric::new(1, true),
                Metric::new(1, true)
            ]
        );
        assert_eq!(stats.duration.value, None);
        assert_eq!(stats.measures()[6].value, None);
    }

    #[test]
    fn missing_tokens_and_overflow_do_not_create_exact_totals() {
        let mut stats = Statistics::default();
        stats.usage(None, Some(u64::MAX));
        stats.usage(Some(0), Some(1));
        assert_eq!(stats.input, Metric::new(0, true));
        assert!(stats.output.partial);
    }

    #[test]
    fn consumed_tokens_distinguish_missing_partial_and_zero_counts() {
        let mut stats = Statistics::default();
        assert_eq!(stats.consumed_tokens(), Metric::default());

        stats.input = Metric::new(0, false);
        assert_eq!(stats.consumed_tokens(), Metric::new(0, true));
        stats.input = Metric::default();
        stats.output = Metric::new(3, false);
        assert_eq!(stats.consumed_tokens(), Metric::new(3, true));
        stats.input = Metric::new(0, false);
        stats.output = Metric::new(0, false);
        assert_eq!(stats.consumed_tokens(), Metric::new(0, false));

        stats.input = Metric::new(4, false);
        stats.output = Metric::new(2, false);
        assert_eq!(stats.consumed_tokens(), Metric::new(6, false));
        stats.input.partial = true;
        assert_eq!(stats.consumed_tokens(), Metric::new(6, true));
        stats.input.partial = false;
        stats.incomplete = true;
        assert_eq!(stats.consumed_tokens(), Metric::new(6, true));
    }

    #[test]
    fn consumed_tokens_overflow_is_unknown() {
        let stats = Statistics {
            input: Metric::new(u64::MAX, false),
            output: Metric::new(1, false),
            ..Default::default()
        };
        assert_eq!(stats.consumed_tokens(), Metric::default());
    }
}
