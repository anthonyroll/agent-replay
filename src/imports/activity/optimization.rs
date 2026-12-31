//! Projection éphémère des traces sélectionnées. Aucune sérialisation des constats.
mod signals;
#[cfg(test)]
mod tests;

use super::{Location, Request, corrections::Choice};
use crate::imports::Harness;
pub(in crate::imports) use signals::Signal;
use std::{
    collections::BTreeMap,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

pub(crate) const VERSION: u8 = 2;

pub(crate) struct Selected {
    pub harness: Harness,
    pub session: usize,
    pub project: Option<String>,
    pub day: Option<jiff::civil::Date>,
    pub request: Request,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Extension {
    Mcp(String),
    Skill(String),
    Hook(String),
    Agent(String),
    Tool(String),
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Call {
    pub success: Option<bool>,
    pub timeout: Option<bool>,
    pub recovery: Option<Location>,
    pub comparable: bool,
    pub millis: Option<u64>,
    pub tokens: Option<u64>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Phase {
    Available,
    Loaded(Option<u64>),
    Permission(Option<bool>),
    Called(Call),
}

#[derive(Debug)]
pub(crate) struct Proof {
    pub agent: Option<usize>,
    pub location: Location,
    pub tool: Option<String>,
    pub phase: Phase,
}

#[derive(Default, Debug)]
pub(crate) struct Measures {
    pub calls: usize,
    pub timed: usize,
    pub millis: u128,
    pub priced: usize,
    pub tokens: u128,
}

impl Measures {
    fn record(&mut self, call: Call) {
        self.calls += 1;
        if let Some(ms) = call.millis {
            self.timed += 1;
            self.millis += u128::from(ms);
        }
        if let Some(n) = call.tokens {
            self.priced += 1;
            self.tokens += u128::from(n);
        }
    }
}

#[derive(Default, Debug)]
pub(crate) struct Counts {
    pub available: usize,
    pub loaded: usize,
    pub calls: Measures,
    pub successes: usize,
    pub failures: Measures,
}

impl Counts {
    fn record(&mut self, phase: Phase) {
        match phase {
            Phase::Available => self.available += 1,
            Phase::Loaded(_) => self.loaded += 1,
            Phase::Called(call) => {
                self.calls.record(call);
                match call.success {
                    Some(true) => self.successes += 1,
                    Some(false) => self.failures.record(call),
                    None => {}
                }
            }
            Phase::Permission(_) => {}
        }
    }
}

#[derive(Debug)]
pub(crate) struct SessionRow {
    pub index: usize,
    pub proofs: Vec<Proof>,
    pub counts: Counts,
    pub invocation_known: bool,
    pub assessments: BTreeMap<Option<String>, Assessment>,
}

#[derive(Debug)]
pub(crate) struct Group {
    pub harness: Harness,
    pub project: Option<String>,
    pub extension: Extension,
    pub sessions: Vec<SessionRow>,
    pub invoked: usize,
    pub evaluable: usize,
    pub unknown: usize,
    pub counts: Counts,
    pub potential: Vec<u64>,
    pub potential_tokens: u128,
    pub candidates: usize,
    pub tools: BTreeMap<Option<String>, Patterns>,
    pub trend: BTreeMap<jiff::civil::Date, (usize, usize)>,
}

#[derive(Debug)]
pub(crate) struct Correction {
    pub harness: Harness,
    pub session: usize,
    pub reason: &'static str,
    pub choice: Option<Choice>,
    pub events: Vec<(Option<usize>, Location)>,
}

#[derive(Default, Debug)]
pub(crate) struct Report {
    pub corrections: Vec<Correction>,
    pub groups: Vec<Group>,
    pub affected: usize,
    pub observable: usize,
    pub incompatible: usize,
    pub unreadable: usize,
    pub partial: usize,
}

// Une session peut fournir plusieurs preuves, mais une seule voix par motif et outil.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Verdict {
    #[default]
    NotApplicable,
    Absent,
    Unknown,
    Observed,
}

impl Verdict {
    fn include(&mut self, value: Option<bool>) {
        match value {
            Some(true) => *self = Self::Observed,
            None if *self != Self::Observed => *self = Self::Unknown,
            Some(false) if *self == Self::NotApplicable => *self = Self::Absent,
            _ => {}
        }
    }
}

#[derive(Default, Debug)]
pub(crate) struct Pattern {
    pub observed: usize,
    pub evaluated: usize,
    pub unknown: usize,
    pub events: usize,
}

#[derive(Default, Debug)]
pub(crate) struct Patterns {
    pub counts: Counts,
    pub timeout: Pattern,
    pub blocked: Pattern,
    pub recovered: Pattern,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Assessment {
    pub timeout: Verdict,
    pub blocked: Verdict,
    pub recovered: Verdict,
}

impl Pattern {
    fn record(&mut self, verdict: Verdict) {
        match verdict {
            Verdict::Observed => {
                self.observed += 1;
                self.evaluated += 1;
            }
            Verdict::Absent => self.evaluated += 1,
            Verdict::Unknown => self.unknown += 1,
            Verdict::NotApplicable => {}
        }
    }
}

impl Assessment {
    fn observe(&mut self, phase: Phase, counts: &mut Patterns) {
        counts.counts.record(phase);
        match phase {
            Phase::Called(call) => {
                self.timeout.include(call.timeout);
                counts.timeout.events += usize::from(call.timeout == Some(true));
                let recovered = match call.success {
                    Some(true) => Some(false),
                    Some(false) if call.recovery.is_some() => Some(true),
                    Some(false) if call.comparable => Some(false),
                    _ => None,
                };
                self.recovered.include(recovered);
                counts.recovered.events += usize::from(recovered == Some(true));
            }
            Phase::Permission(blocked) => {
                self.blocked.include(blocked);
                counts.blocked.events += usize::from(blocked == Some(true));
            }
            _ => {}
        }
    }

    fn finish(mut self, complete: bool) -> Self {
        if !complete {
            for v in [&mut self.timeout, &mut self.blocked, &mut self.recovered] {
                if *v == Verdict::Absent {
                    *v = Verdict::Unknown;
                }
            }
        }
        self
    }
}

impl Group {
    fn record(
        &mut self,
        index: usize,
        day: Option<jiff::civil::Date>,
        proofs: Vec<Proof>,
        complete: bool,
    ) -> bool {
        let mut counts = Counts::default();
        let mut assessments = BTreeMap::<_, Assessment>::new();
        let mut load = None;
        for proof in &proofs {
            self.counts.record(proof.phase);
            counts.record(proof.phase);
            if let Phase::Loaded(tokens) = proof.phase {
                load = tokens;
            }
            if matches!(proof.phase, Phase::Called(_) | Phase::Permission(_)) {
                let tool = self.tools.entry(proof.tool.clone()).or_default();
                assessments
                    .entry(proof.tool.clone())
                    .or_default()
                    .observe(proof.phase, tool);
            }
        }
        let mut affected = false;
        for (name, assessment) in &mut assessments {
            *assessment = assessment.finish(complete);
            let patterns = self.tools.get_mut(name).unwrap();
            for (pattern, verdict) in [
                (&mut patterns.timeout, assessment.timeout),
                (&mut patterns.blocked, assessment.blocked),
                (&mut patterns.recovered, assessment.recovered),
            ] {
                pattern.record(verdict);
                affected |= verdict == Verdict::Observed;
            }
        }
        let invoked = counts.calls.calls > 0;
        self.invoked += usize::from(invoked);
        // Une annonce seule ne dit rien sur la collecte des appels.
        let denied = assessments.values().any(|a| a.blocked == Verdict::Observed);
        let known = invoked || complete && (counts.loaded > 0 || denied);
        if known {
            self.evaluable += 1;
            if let Some(day) = day {
                let pair = self.trend.entry(day).or_default();
                pair.0 += usize::from(invoked);
                pair.1 += 1;
            }
        }
        if !invoked && complete && counts.loaded > 0 {
            self.candidates += counts.loaded;
            // Impossible de séparer deux relevés du même chargement dans une session.
            if counts.loaded == 1
                && let Some(n) = load
            {
                self.potential.push(n);
                self.potential_tokens += u128::from(n);
            }
        }
        self.sessions.push(SessionRow {
            index,
            proofs,
            counts,
            invocation_known: known,
            assessments,
        });
        affected
    }
}

impl Report {
    pub(crate) fn read(
        scope: impl IntoIterator<Item = Selected>,
        cancelled: &Arc<AtomicBool>,
    ) -> Self {
        let mut report = Self::default();
        let mut buckets = BTreeMap::<_, (usize, BTreeMap<Extension, Group>)>::new();
        for Selected {
            harness,
            session,
            project,
            day,
            mut request,
        } in scope
        {
            if cancelled.load(Ordering::Relaxed) {
                return Self::default();
            }
            let (total, groups) = buckets
                .entry((project.clone(), harness.label()))
                .or_default();
            *total += 1;
            request.cancelled = cancelled.clone();
            let Some(trace) = request.read() else {
                report.unreadable += 1;
                continue;
            };
            for marker in &trace.corrections.markers {
                report.corrections.push(Correction {
                    harness,
                    session,
                    reason: marker.reason,
                    choice: marker.choice,
                    events: marker
                        .events
                        .iter()
                        .filter_map(|&i| {
                            let event = &trace.events[i];
                            Some((event.agent, Location::of(event)?))
                        })
                        .collect(),
                });
            }
            let observations = trace.observations();
            report.partial += usize::from(trace.missing_records);
            report.observable += usize::from(!observations.is_empty());
            if observations.is_empty() && trace.events.iter().all(|e| e.fact.is_none()) {
                report.incompatible += 1;
                *total -= 1;
            }
            let mut affected = false;
            for (extension, proofs) in observations {
                let group = groups.entry(extension.clone()).or_insert_with(|| Group {
                    harness,
                    project: project.clone(),
                    extension,
                    sessions: Vec::new(),
                    invoked: 0,
                    evaluable: 0,
                    unknown: 0,
                    counts: Counts::default(),
                    potential: Vec::new(),
                    potential_tokens: 0,
                    candidates: 0,
                    tools: BTreeMap::new(),
                    trend: BTreeMap::new(),
                });
                affected |= group.record(session, day, proofs, !trace.missing_records);
            }
            report.affected += usize::from(affected);
        }
        for (total, groups) in buckets.into_values() {
            for mut group in groups.into_values() {
                group.unknown = total - group.evaluable;
                report.groups.push(group);
            }
        }
        report
    }
}
