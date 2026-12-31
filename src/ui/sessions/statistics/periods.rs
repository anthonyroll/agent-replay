//! Une session donne au plus une valeur par mesure. Les bornes portent sur
//! la session entière, les compteurs uniquement sur le fil retenu.
use super::{AgentReplay, Harness, Origin, Session, short_id};
use crate::imports::activity::{
    Request, Trace,
    corrections::Profile,
    narrative::{ActionKind, FactKind},
};
use jiff::{Timestamp, civil::Date, tz::TimeZone};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Scope {
    project: String,
    harness: &'static str,
    model: String,
    child: bool,
}

impl Scope {
    pub fn label(&self) -> String {
        let kind = if self.child {
            "Sous-agent"
        } else {
            "Fil principal"
        };
        format!(
            "{} · {} · {} · {kind}",
            self.project, self.harness, self.model
        )
    }

    fn from_session(
        view: &AgentReplay,
        harness: Harness,
        root: &Session,
        s: &Session,
    ) -> Option<Self> {
        Some(Self {
            project: view.review_project(harness, root)?.to_owned(),
            harness: harness.label(),
            model: model(s)?.to_owned(),
            child: s.origin == Origin::Agent,
        })
    }

    pub fn choices(view: &AgentReplay) -> Vec<Self> {
        let mut choices = BTreeSet::new();
        for browser in view.all_browsers() {
            for root in browser.library.iter().flat_map(|lib| &lib.sessions) {
                for s in std::iter::once(root).chain(&root.agents) {
                    if let Some(scope) = Self::from_session(view, browser.harness, root, s) {
                        choices.insert(scope);
                    }
                }
            }
        }
        choices.into_iter().collect()
    }

    pub fn current(view: &AgentReplay) -> Option<Self> {
        let browser = view.browsers().0;
        let root = browser.library.as_ref()?.sessions.get(browser.session)?;
        let s = browser
            .agent
            .and_then(|i| root.agents.get(i))
            .unwrap_or(root);
        Self::from_session(view, browser.harness, root, s)
    }

    fn select<'a>(
        &self,
        view: &AgentReplay,
        harness: Harness,
        root: &'a Session,
    ) -> Result<&'a Session, Omission> {
        if self.harness != harness.label() {
            return Err(Omission::Excluded("Autre harness"));
        }
        match view.review_project(harness, root) {
            None => return Err(Omission::Unknown("Projet inconnu ou ambigu")),
            Some(p) if p != self.project => return Err(Omission::Excluded("Autre projet")),
            _ => {}
        }
        let mut threads = std::iter::once(root)
            .chain(&root.agents)
            .filter(|s| (s.origin == Origin::Agent) == self.child)
            .peekable();
        if threads.peek().is_none() {
            return Err(Omission::Excluded("Autre type de fil"));
        }
        let mut selected = None;
        let mut unknown = false;
        for thread in threads {
            match model(thread) {
                None => unknown = true,
                Some(m) if m == self.model => {
                    if selected.is_some() {
                        return Err(Omission::Unknown("Plusieurs fils correspondants"));
                    }
                    selected = Some(thread);
                }
                _ => {}
            }
        }
        selected.ok_or(if unknown {
            Omission::Unknown("Modèle absent ou multiple")
        } else {
            Omission::Excluded("Autre modèle")
        })
    }
}

fn model(s: &Session) -> Option<&str> {
    let name = s.models.first()?;
    (s.models.len() == 1 && !name.trim().is_empty()).then_some(name)
}

enum Omission {
    Excluded(&'static str),
    Unknown(&'static str),
}

pub(super) struct Periods {
    pub bounds: (i128, i128),
    pub from: Option<Date>,
    pub until: Option<Date>,
}

fn instant(text: &str) -> Option<i128> {
    Some(text.parse::<Timestamp>().ok()?.as_nanosecond())
}

impl Periods {
    fn side(&self, root: &Session, zone: &TimeZone) -> Result<usize, Omission> {
        let unknown = || Omission::Unknown("Dates incomplètes");
        let start = instant(root.first_activity_at()).ok_or_else(unknown)?;
        let end = instant(root.activity_at()).ok_or_else(unknown)?;
        if root.stats.incomplete {
            return Err(Omission::Unknown("Journal incomplet"));
        }
        if end < start {
            return Err(unknown());
        }
        if self.from.is_some_and(|date| {
            super::time::local(root.first_activity_at(), zone).is_none_or(|t| t.date() < date)
        }) || self.until.is_some_and(|date| {
            super::time::local(root.activity_at(), zone).is_none_or(|t| t.date() > date)
        }) {
            return Err(Omission::Excluded("Hors période"));
        }
        let (left, right) = self.bounds;
        if end < left {
            Ok(0)
        } else if start > right || (start == right && left == right) {
            Ok(1)
        } else if left != right {
            Err(Omission::Excluded("Intervalle incertain"))
        } else {
            Err(Omission::Excluded("À cheval sur le repère"))
        }
    }

    pub fn collect(&self, view: &AgentReplay, scope: &Scope) -> Batch {
        let mut batch = Batch::default();
        for browser in view.all_browsers() {
            let Some(library) = &browser.library else {
                continue;
            };
            for root in &library.sessions {
                let choice = scope
                    .select(view, browser.harness, root)
                    .and_then(|thread| self.side(root, &view.time_zone).map(|side| (thread, side)));
                match choice {
                    Ok((thread, side)) => {
                        let stats = thread.stats.measures();
                        batch.jobs.push(Job {
                            request: library
                                .thread_activity_request(thread, &root.id)
                                .with_hooks(Profile::new(
                                    view.preferences.as_deref(),
                                    browser.harness,
                                    thread,
                                )),
                            name: format!(
                                "{} · {} · {}",
                                super::list::title(root, &view.time_zone),
                                thread.source(),
                                short_id(thread)
                            ),
                            side,
                            source: (thread.native, thread.otel),
                            compactions: stats[6].value.filter(|_| !stats[6].partial),
                            calls: stats[4].value.filter(|_| !stats[4].partial),
                            incomplete: thread.stats.incomplete,
                        });
                    }
                    Err(reason) => batch.report.omit(reason),
                }
            }
        }
        batch
    }
}

struct Job {
    request: Request,
    name: String,
    side: usize,
    source: (bool, bool),
    compactions: Option<u64>,
    calls: Option<u64>,
    incomplete: bool,
}

#[derive(Default)]
pub(super) struct Batch {
    jobs: Vec<Job>,
    report: Report,
}

impl Batch {
    pub fn read(mut self, cancelled: &Arc<AtomicBool>) -> Report {
        for mut job in self.jobs {
            if cancelled.load(Ordering::Relaxed) {
                break;
            }
            job.request.cancelled = cancelled.clone();
            let Some(trace) = job.request.read() else {
                self.report
                    .omit(Omission::Unknown("Source indisponible ou modifiée"));
                continue;
            };
            if job.incomplete {
                self.report.omit(Omission::Unknown("Fil incomplet"));
                continue;
            }
            let initial = trace
                .history(None)
                .and_then(|h| h.initial)
                .and_then(|i| trace.events[i].context.as_ref())
                .map(|r| r.tokens);
            let repeats = job.calls.and_then(|calls| repetitions(&trace, calls));
            let corrections = trace.corrections.total;
            let values = [initial, job.compactions, repeats, corrections.map(|c| c.0)];
            self.report.sides[job.side].push(Sample {
                name: job.name,
                source: job.source,
                hooks: corrections.map(|c| c.1),
                values,
            });
        }
        self.report
    }
}

// Même convention que les périodes d’un compactage : un appel supplémentaire
// au même outil. Aucune identité ni aucun argument ne sort de la lecture.
fn repetitions(trace: &Trace, calls: u64) -> Option<u64> {
    let mut names = BTreeSet::new();
    let mut ids = BTreeMap::new();
    let mut count = 0;
    for event in trace.events.iter().filter(|e| e.agent.is_none()) {
        let Some(fact) = event.fact.as_deref() else {
            continue;
        };
        let FactKind::Action { name, nature, .. } = &fact.kind else {
            continue;
        };
        if matches!(
            fact.technical_type.as_deref(),
            Some("skill.invoked" | "event_msg.skill_invoked")
        ) {
            continue;
        }
        // Deux serveurs peuvent proposer le même nom. Sans nom qualifié,
        // leurs appels ne prouvent pas la répétition du même outil.
        if name.is_empty()
            || name == "Outil"
            || *nature == ActionKind::Mcp && !name.starts_with("mcp__")
        {
            return None;
        }
        if let Some(id) = &fact.technical_id
            && let Some(previous) = ids.insert(id, name)
        {
            if previous != name {
                return None;
            }
            continue;
        }
        names.insert(name);
        count += 1;
    }
    (calls == count).then(|| calls - names.len() as u64)
}

struct Sample {
    hooks: Option<u8>,
    name: String,
    source: (bool, bool),
    values: [Option<u64>; 4],
}

#[derive(Default)]
pub(super) struct Report {
    sides: [Vec<Sample>; 2],
    omitted: BTreeMap<&'static str, usize>,
    excluded: usize,
    unknown: usize,
}

pub(super) const MEASURES: [(&str, &str, &str); 4] = [
    ("change-context", "Contexte initial", "tokens"),
    ("change-compactions", "Compactages", "compactages"),
    ("change-repeats", "Répétitions d’outils", "appels répétés"),
    (
        "change-corrections",
        "Corrections confirmées via les hooks",
        "corrections",
    ),
];

impl Report {
    fn omit(&mut self, reason: Omission) {
        let label = match reason {
            Omission::Excluded(reason) => {
                self.excluded += 1;
                reason
            }
            Omission::Unknown(reason) => {
                self.unknown += 1;
                reason
            }
        };
        *self.omitted.entry(label).or_default() += 1;
    }

    pub fn summary(&self) -> String {
        let [a, b] = self.sides.each_ref().map(Vec::len);
        let mut lines = vec![format!(
            "Sessions incluses · {a} avant, {b} après · {} exclues · {} inconnues",
            self.excluded, self.unknown
        )];
        for (reason, count) in &self.omitted {
            lines.push(format!("{reason} · {count}"));
        }
        let missing = self
            .sides
            .iter()
            .flatten()
            .filter(|s| s.values[0].is_none())
            .count();
        if missing > 0 {
            lines.push(format!("Contexte initial inconnu · {missing}"));
        }
        lines.join("\n")
    }

    pub fn measure(&self, index: usize) -> String {
        let (_, _, unit) = MEASURES[index];
        let mut sources = BTreeSet::new();
        let [a, b] = self.sides.each_ref().map(|side| {
            let values = side
                .iter()
                .filter_map(|s| {
                    let n = s.values[index]?;
                    sources.insert((s.source, if index == 3 { s.hooks } else { None }));
                    Some(n)
                })
                .collect::<Vec<_>>();
            let count = values.len();
            let median = median(values);
            let value = quantity(median, unit);
            (median, format!("{value} ({count} / {})", side.len()))
        });
        let delta = match (a.0, b.0) {
            (Some(before), Some(after)) if sources.len() == 1 => difference(before, after, unit),
            (None, _) | (_, None) if index == 3 => {
                "Écart suspendu · hooks requis sur les deux périodes et repères à qualifier"
                    .to_owned()
            }
            (None, _) | (_, None) => {
                "Écart indisponible · aucune valeur complète d’un côté".to_owned()
            }
            _ => "Écart suspendu · couvertures incompatibles".to_owned(),
        };
        format!("Avant {} · Après {}\n{delta}", a.1, b.1)
    }

    const PAGE_SIZE: usize = 10;

    pub fn pages(&self) -> usize {
        (self.sides[0].len() + self.sides[1].len()).div_ceil(Self::PAGE_SIZE)
    }

    pub fn individual(&self, page: usize) -> String {
        let mut skip = page * Self::PAGE_SIZE;
        let mut lines = Vec::new();
        for (side, samples) in ["Avant", "Après"].into_iter().zip(&self.sides) {
            for sample in samples
                .iter()
                .skip(skip)
                .take(Self::PAGE_SIZE - lines.len())
            {
                let values = sample
                    .values
                    .into_iter()
                    .zip(MEASURES)
                    .map(|(value, (_, _, unit))| quantity(value.map(|n| u128::from(n) * 2), unit))
                    .collect::<Vec<_>>()
                    .join(" · ");
                lines.push(format!("{side} · {}\n{values}", sample.name));
            }
            skip = skip.saturating_sub(samples.len());
        }
        lines.join("\n")
    }
}

// Demi-unités exactes, y compris pour deux valeurs u64 maximales.
fn median(mut values: Vec<u64>) -> Option<u128> {
    if values.is_empty() {
        return None;
    }
    values.sort_unstable();
    let n = values.len();
    Some(u128::from(values[(n - 1) / 2]) + u128::from(values[n / 2]))
}

fn amount(halves: u128) -> String {
    let mut text = (halves / 2).to_string();
    for i in (1..text.len()).rev().skip(2).step_by(3) {
        text.insert(i, ' ');
    }
    if !halves.is_multiple_of(2) {
        text.push_str(",5");
    }
    text
}

fn quantity(value: Option<u128>, unit: &str) -> String {
    let Some(halves) = value else {
        return format!("— {unit}");
    };
    let unit = match (halves, unit) {
        (2, "appels répétés") => "appel répété",
        (2, _) => unit.trim_end_matches('s'),
        _ => unit,
    };
    format!("{} {unit}", amount(halves))
}

fn difference(before: u128, after: u128, unit: &str) -> String {
    let sign = match after.cmp(&before) {
        std::cmp::Ordering::Equal => return "Identique".to_owned(),
        std::cmp::Ordering::Greater => "+",
        std::cmp::Ordering::Less => "−",
    };
    let diff = after.abs_diff(before);
    let mut text = format!("{sign}{}", quantity(Some(diff), unit));
    if let Some(tenths) = (diff * 1000 + before / 2).checked_div(before) {
        let integer = tenths / 10;
        let decimal = tenths % 10;
        text.push_str(&format!(" · {sign}{integer}"));
        if decimal != 0 {
            text.push_str(&format!(",{decimal}"));
        }
        text.push_str(" %");
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_confirmed_counts_under_the_same_hooks_can_be_compared() {
        let sample = |hooks: Option<u8>, total| Sample {
            name: "demo".into(),
            source: (true, false),
            hooks,
            values: [None, None, None, total],
        };
        let mut report = Report::default();
        report.sides[0].push(sample(None, None));
        report.sides[1].push(sample(Some(2), Some(1)));
        assert!(report.measure(3).contains("Avant — corrections (0 / 1)"));
        report.sides[0].push(sample(Some(1), Some(0)));
        assert!(report.measure(3).contains("couvertures incompatibles"));
        report.sides[0][1].hooks = Some(2);
        assert!(report.measure(3).contains("+1 correction"));
    }
}
