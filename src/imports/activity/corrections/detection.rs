use super::edits::Edit;
use super::{
    Choice, Coverage, Event, Hook, Input, Marker, Profile, Record, Review, Trace, hash, load,
};
use crate::imports::Harness;
use crate::imports::activity::{Track, narrative::FactKind};
use std::collections::{BTreeMap, HashMap, HashSet};

const SECOND: u64 = 1_000_000_000;

fn stamp(event: &Event) -> Option<u64> {
    event.at?.try_into().ok()
}

// Les dépôts sans identifiant ne peuvent viser qu’un événement du bon
// type, unique dans le voisinage temporel de la session entière.
fn timed_matches<'a>(
    records: &'a [Record],
    candidates: &[Vec<(u64, usize)>; 4],
) -> HashMap<usize, &'a Record> {
    let mut matched = HashMap::new();
    for r in records {
        let events = &candidates[r.hook as usize];
        let tolerance = if r.hook == Hook::UserPromptSubmit {
            5 * SECOND
        } else {
            SECOND
        };
        let start = events.partition_point(|(at, _)| *at < r.at.saturating_sub(tolerance));
        let end = events.partition_point(|(at, _)| *at <= r.at.saturating_add(tolerance));
        if let [(at, i)] = &events[start..end]
            && (r.start..r.until).contains(at)
        {
            matched.entry(*i).or_insert(r);
        }
    }
    matched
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
        if !self.timed.is_empty() || !self.records.is_empty() {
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
        let mut candidates: [Vec<(u64, usize)>; 4] = Default::default();
        // Un rollout peut doubler une demande dans response_item.message.
        let codex_messages = profile.harness == Harness::Codex
            && events.iter().any(|e| {
                e.agent.is_none()
                    && e.fact.as_ref().is_some_and(|f| {
                        f.technical_type.as_deref() == Some("event_msg.user_message")
                    })
            });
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
            let Some(at) = stamp(e) else { continue };
            let hook = match &f.kind {
                FactKind::User(_)
                    if e.agent.is_none()
                        && (!codex_messages
                            || f.technical_type.as_deref() == Some("event_msg.user_message")) =>
                {
                    Hook::UserPromptSubmit
                }
                FactKind::Result {
                    success: Some(success),
                    ..
                } if profile.harness == Harness::Copilot
                    && f.technical_type.as_deref() == Some("tool.execution_complete") =>
                {
                    if *success {
                        Hook::PostToolUse
                    } else {
                        Hook::PostToolUseFailure
                    }
                }
                _ => continue,
            };
            candidates[hook as usize].push((at, i));
        }
        let timed = timed_matches(&self.timed, &candidates);
        let mut previous_request = None;
        let mut previous_failure = HashMap::<_, (usize, &String, &String, u64)>::new();
        let mut previous_edit = HashMap::<_, (usize, usize, Option<&Edit>, u64)>::new();
        let mut compact = HashMap::new();
        let mut missing = [false; 4];
        let mut main = [false; 4];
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
                if codex_messages && f.technical_type.as_deref() != Some("event_msg.user_message") {
                    continue;
                }
                previous_failure.remove(&e.agent);
                if e.agent.is_none() {
                    let Some(&record) = timed.get(&i) else {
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
            if profile.harness == Harness::Copilot
                && f.technical_type.as_deref() != Some("tool.execution_complete")
            {
                continue;
            }
            let previous = previous_failure.remove(&e.agent);
            let id = f.technical_id.as_deref().unwrap_or_default();
            let edit = edits.get(&(e.agent, id)).copied();
            let begin = trace.exchanges.calls.get(&i).copied();
            let command = self.commands.get(&(e.agent, e.position)).filter(|_| {
                success.is_none()
                    && matches!(begin.and_then(|j| events[j].fact.as_deref()).map(|f| &f.kind),
                    Some(FactKind::Action {name, ..}) if name == "exec_command")
            });
            let success = success.or_else(|| command.map(|c| c.success));
            let error = error
                .as_ref()
                .or_else(|| command.and_then(|c| c.error.as_ref()));
            if success.is_none() && edit.is_none() && profile.harness != Harness::Claude {
                if e.agent.is_none() {
                    missing[Hook::PostToolUse as usize] = true;
                    missing[Hook::PostToolUseFailure as usize] = true;
                    missing[Hook::PreToolUse as usize] = true;
                }
                continue;
            }
            let failed = success == Some(false);
            let hook = match (failed, profile.harness) {
                (true, Harness::Codex) => Hook::PreToolUse,
                (true, _) => Hook::PostToolUseFailure,
                _ => Hook::PostToolUse,
            };
            // Certains journaux ne donnent que la confirmation du patch.
            // Elle atteste l'édition mais jamais le début d'un appel en échec.
            let call = match begin {
                Some(begin) if events[begin].position < e.position => &events[begin],
                None if edit.is_some() && !failed => e,
                _ => {
                    missing[hook as usize] = true;
                    continue;
                }
            };
            if self.unbound.contains(&(call.agent, call.position))
                || call.at.is_none_or(|t| t > i128::from(at))
                || id.is_empty()
                || ambiguous.contains(id)
            {
                missing[hook as usize] = true;
                continue;
            }
            let by_id = |hook, reference: u64| {
                self.records.get(id)?.iter().find(|r| {
                    r.hook == hook
                        && (r.start..r.until).contains(&at)
                        && (r.start..r.until).contains(&reference)
                        && reference.abs_diff(r.at) <= 30 * SECOND
                })
            };
            // Codex lance PreToolUse avant de connaître le résultat. Un succès
            // atteste la couverture, sans alimenter la détection des échecs.
            let before = if profile.harness == Harness::Codex && begin.is_some() {
                stamp(call).and_then(|t| by_id(Hook::PreToolUse, t))
            } else {
                None
            };
            if profile.harness == Harness::Codex && !failed && begin.is_some() {
                if let Some(r) = before {
                    self.review.observe(r);
                    main[Hook::PreToolUse as usize] |= e.agent.is_none();
                } else if e.agent.is_none() {
                    missing[Hook::PreToolUse as usize] = true;
                }
            }
            let record = if hook == Hook::PreToolUse {
                before
            } else {
                by_id(hook, at).or_else(|| timed.get(&i).copied().filter(|r| r.hook == hook))
            };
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
            let patch = self
                .edits
                .as_ref()
                .and_then(|edits| edits.get(e.agent, e.position));
            let target = match call.fact.as_deref().map(|f| &f.kind) {
                Some(FactKind::Action { target, .. }) => target.as_deref(),
                _ => None,
            };
            let path = match profile.harness {
                Harness::Claude => target,
                _ => patch.map(|p| p.path.as_str()),
            };
            let Some(path) = path.filter(|s| !s.is_empty()) else {
                continue;
            };
            let previous = previous_edit.remove(path);
            let Some(r) = record else { continue };
            let patch = patch.filter(|p| p.path == path);
            previous_edit.insert(path, (edit, i, patch, r.start));
            let Some((last, result, first, start)) = previous else {
                continue;
            };
            let earlier = &events[result];
            if start != r.start || earlier.at >= call.at || earlier.at.is_none() {
                continue;
            }
            let change = first.zip(patch).and_then(|(a, b)| a.reversed_by(b));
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
