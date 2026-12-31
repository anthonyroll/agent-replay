use super::{
    Choice, Coverage, Event, Hook, Input, Marker, Profile, Record, Review, Trace, hash, load,
};
use crate::imports::activity::{Track, narrative::FactKind};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};

const SECOND: u64 = 1_000_000_000;

fn stamp(event: &Event) -> Option<u64> {
    event.at?.try_into().ok()
}

// Les deux faces d'un patch validé conservent les positions et le contexte.
// Un simple nom de fichier ou un nombre égal de lignes ne prouve rien.
fn face(patch: &Value, old: bool) -> Option<Vec<(u64, Vec<&str>)>> {
    patch["structuredPatch"]
        .as_array()?
        .iter()
        .map(|h| {
            let start = h[if old { "oldStart" } else { "newStart" }].as_u64()?;
            let mut lines = Vec::new();
            for line in h["lines"].as_array()? {
                let line = line.as_str()?;
                if !line.starts_with(if old { '+' } else { '-' }) {
                    lines.push(line.get(1..)?);
                }
            }
            Some((start, lines))
        })
        .collect()
}

fn reversed(first: &Value, second: &Value) -> Option<bool> {
    let before = face(first, true)?;
    let after = face(first, false)?;
    let next = face(second, false)?;
    if before == after || after == next || after != face(second, true)? {
        return None;
    }
    Some(before == next)
}

impl Review {
    fn mark(&mut self, profile: &Profile, trace: &Trace, reason: &'static str, events: Vec<usize>) {
        let keys = events
            .iter()
            .map(|&i| profile.event_key(&trace.events[i]))
            .collect::<Vec<_>>();
        self.markers.push(Marker {
            reason,
            key: hash((reason, keys)),
            events,
            choice: None,
        });
    }

    fn observe(&mut self, r: &Record) {
        let c = self.coverage.entry(r.start).or_insert(Coverage {
            hook: r.hook,
            first: r.at,
            last: r.at,
            count: 0,
        });
        c.first = c.first.min(r.at);
        c.last = c.last.max(r.at);
        c.count += 1;
    }
}

impl Input {
    pub(in crate::imports::activity) fn finish(mut self, trace: &Trace) -> Review {
        let Some(profile) = self.profile.take() else {
            return self.review;
        };
        let notes: BTreeMap<u64, Choice> = load(&profile.notes).unwrap_or_else(|_| {
            self.review.incomplete = true;
            BTreeMap::new()
        });
        if !self.prompts.is_empty() || !self.records.is_empty() {
            self.detect(&profile, trace);
        }
        for marker in &mut self.review.markers {
            marker.choice = notes
                .get(&marker.key)
                .copied()
                .filter(|c| *c != Choice::Manual);
        }
        // Un total de corrections exige une qualification humaine de chaque
        // signal du fil et une même couverture pendant toute la session.
        if let Some((_, mask)) = self.review.total {
            let mut confirmed = HashSet::new();
            for marker in &self.review.markers {
                let target = marker.events[1];
                if trace.events[target].agent.is_some() {
                    continue;
                }
                match marker.choice {
                    Some(Choice::Confirm) => {
                        confirmed.insert(target);
                    }
                    Some(Choice::Dismiss) => {}
                    _ => {
                        self.review.total = None;
                        break;
                    }
                }
            }
            if self.review.total.is_some() {
                self.review.total = Some((confirmed.len() as u64, mask));
            }
        }
        if notes.values().any(|c| *c == Choice::Manual) {
            for (i, event) in trace.events.iter().enumerate() {
                let key = profile.manual_key(event);
                if notes.get(&key) == Some(&Choice::Manual) {
                    self.review.markers.push(Marker {
                        reason: "Événement marqué",
                        key,
                        events: vec![i],
                        choice: Some(Choice::Manual),
                    });
                }
            }
        }
        self.review.markers.sort_by_key(|m| m.events[0]);
        self.review
    }

    fn detect(&mut self, profile: &Profile, trace: &Trace) {
        let events = &trace.events;
        let mut ids = HashSet::new();
        let mut ambiguous = HashSet::new();
        let mut requests = Vec::new();
        let mut edits = HashMap::new();
        for (i, e) in events.iter().enumerate() {
            let Some(f) = &e.fact else { continue };
            if let Some(id) = f.technical_id.as_deref() {
                if e.edit.is_some() {
                    edits.insert((e.agent, id), i);
                } else if matches!(f.kind, FactKind::Action { .. }) && !ids.insert(id) {
                    ambiguous.insert(id);
                }
            }
            if e.agent.is_none()
                && matches!(f.kind, FactKind::User(_))
                && let Some(at) = stamp(e)
            {
                requests.push((at, i));
            }
        }
        // UserPromptSubmit n'a pas d'identifiant d'appel. Exiger une unique
        // demande proche dans la session, y compris en présence de doublons.
        let mut prompts = HashMap::new();
        for r in &self.prompts {
            let start = requests.partition_point(|(at, _)| *at < r.at.saturating_sub(5 * SECOND));
            let end = requests.partition_point(|(at, _)| *at <= r.at.saturating_add(5 * SECOND));
            if let [(at, i)] = &requests[start..end]
                && (r.start..r.until).contains(at)
            {
                prompts.entry(*i).or_insert(r);
            }
        }
        let mut previous_request = None;
        let mut previous_failure = HashMap::<_, (usize, &String, &String, u64)>::new();
        let mut previous_edit = HashMap::<_, (usize, usize, Option<&Value>, u64)>::new();
        let mut compact = HashMap::new();
        let mut missing = [false; 3];
        let mut main = [false; 3];
        for (i, e) in events.iter().enumerate() {
            let Some(f) = &e.fact else { continue };
            if e.agent.is_some_and(|a| !profile.agents[a].1)
                || self.unbound.contains(&(e.agent, e.position))
            {
                continue;
            }
            let Some(at) = stamp(e) else { continue };
            if e.track == Track::Compaction {
                compact.insert(e.agent, i);
            }
            if matches!(f.kind, FactKind::MissingRequest) {
                previous_failure.remove(&e.agent);
                if e.agent.is_none() {
                    previous_request = None;
                }
            }
            if let FactKind::User(text) = &f.kind {
                previous_failure.remove(&e.agent);
                if e.agent.is_none() {
                    let Some(&record) = prompts.get(&i) else {
                        missing[Hook::UserPromptSubmit as usize] = true;
                        previous_request = None;
                        continue;
                    };
                    self.review.observe(record);
                    main[record.hook as usize] = true;
                    if let Some((last, prior, start)) =
                        previous_request.replace((i, text, record.start))
                        && start == record.start
                        && prior == text
                        && !text.trim().is_empty()
                        && events[last].position < e.position
                    {
                        self.review
                            .mark(profile, trace, "Même demande textuelle", vec![last, i]);
                    }
                }
                continue;
            }
            let FactKind::Result { success, error, .. } = &f.kind else {
                continue;
            };
            let id = f.technical_id.as_deref().unwrap_or_default();
            let edit = edits.get(&(e.agent, id)).copied();
            let failed = *success == Some(false);
            let hook = if failed {
                Hook::PostToolUseFailure
            } else {
                Hook::PostToolUse
            };
            let record = self.records.get(id).and_then(|records| {
                records.iter().find(|r| {
                    r.hook == hook
                        && (r.start..r.until).contains(&at)
                        && at.abs_diff(r.at) <= 30 * SECOND
                        && !ambiguous.contains(id)
                })
            });
            let previous = previous_failure.remove(&e.agent);
            let Some(&begin) = trace.exchanges.calls.get(&i) else {
                missing[hook as usize] = true;
                continue;
            };
            let call = &events[begin];
            if self.unbound.contains(&(call.agent, call.position))
                || call.position >= e.position
                || call.at.is_none_or(|t| t > i128::from(at))
            {
                missing[hook as usize] = true;
                continue;
            }
            if let Some(r) = record {
                self.review.observe(r);
                main[hook as usize] |= e.agent.is_none();
            } else if e.agent.is_none() {
                missing[hook as usize] = true;
            }
            if failed {
                let Some(r) = record else { continue };
                if let Some(&cut) = compact.get(&e.agent)
                    && events[cut].position < call.position
                    && events[cut].at < call.at
                {
                    self.review.mark(
                        profile,
                        trace,
                        "Échec après compactage · causalité inconnue",
                        vec![cut, i],
                    );
                }
                if let (Some(op), Some(message)) = (&f.operation, error)
                    && !message.trim().is_empty()
                {
                    if let Some((last, operation, reason, start)) = previous
                        && operation == op
                        && message == reason
                        && start == r.start
                        && events[last].position < call.position
                        && events[last].at <= call.at
                    {
                        let mut sequence = vec![last, i];
                        if let Some(&ok) = trace.exchanges.recoveries.get(&i)
                            && ok > i
                        {
                            sequence.push(ok);
                        }
                        self.review
                            .mark(profile, trace, "Échecs identiques successifs", sequence);
                    }
                    previous_failure.insert(e.agent, (i, op, message, r.start));
                }
                continue;
            }
            let Some(edit) = edit else { continue };
            let Some(FactKind::Action {
                target: Some(path), ..
            }) = call.fact.as_deref().map(|f| &f.kind)
            else {
                continue;
            };
            let previous = previous_edit.remove(path);
            let Some(r) = record else { continue };
            let patch = self
                .patches
                .get(&(e.agent, e.position))
                .filter(|p| p["filePath"].as_str() == Some(path.as_str()));
            previous_edit.insert(path, (edit, i, patch, r.start));
            let Some((last, result, first, start)) = previous else {
                continue;
            };
            let earlier = &events[result];
            if start != r.start || earlier.at >= call.at || earlier.at.is_none() {
                continue;
            }
            let change = first.zip(patch).and_then(|(a, b)| reversed(a, b));
            let reason = if earlier.agent.is_some() && e.agent.is_none() && change.is_some() {
                "Travail de sous-agent remplacé · même passage"
            } else if earlier.agent == e.agent && earlier.position < call.position {
                if change == Some(true) {
                    "Édition annulée · diff inverse"
                } else {
                    "Nouvelle édition du même fichier"
                }
            } else {
                continue;
            };
            self.review.mark(profile, trace, reason, vec![last, edit]);
        }
        if self.review.incomplete
            || trace.missing_records
            || events.iter().any(|e| e.agent.is_none() && e.at.is_none())
        {
            return;
        }
        let mut mask = 0;
        for (&start, coverage) in &self.review.coverage {
            let hook = coverage.hook;
            if !main[hook as usize]
                || missing[hook as usize]
                || !self.review.windows.iter().any(|w| {
                    w.start == start
                        && i128::from(w.start) <= trace.first
                        && i128::from(w.end.unwrap_or_else(super::now)) > trace.last
                })
            {
                return;
            }
            mask |= 1 << (hook as u8);
        }
        if mask != 0 {
            self.review.total = Some((0, mask));
        }
    }
}
