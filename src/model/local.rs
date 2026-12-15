//! Documents explicitement choisis pour la revue. Aucun lien avec l’index.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Read,
    path::Path,
};

use serde::Deserialize;

use super::{CheckStatus, Compliance};
use crate::imports::{Harness, Origin, Session};

pub(crate) struct Rule {
    pub line: usize,
    pub text: String,
    proposals: BTreeMap<String, Proposal>,
}

impl Rule {
    pub fn proposal(&self) -> String {
        if !self.proposals.is_empty() {
            return self
                .proposals
                .values()
                .map(Proposal::description)
                .collect::<Vec<_>>()
                .join("\n\n");
        }
        let text = self
            .text
            .trim_end_matches('.')
            .to_lowercase()
            .replace('’', "'");
        match text.as_str() {
            "le cœur métier ne doit pas dépendre de l'infrastructure"
            | "le domaine ne doit pas dépendre de l'infrastructure" => {
                "Analyse statique · Interdire les imports de l’infrastructure depuis le domaine.\nExemple conforme · Injecter le protocole OrderRepository du domaine.\nViolation · Importer directement le stockage SQLite."
            }
            _ => {
                "À apprécier · Précisez le critère observable, un exemple conforme et une violation."
            }
        }.into()
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Declaration {
    line: usize,
    rule: String,
    proposal: Proposal,
}

#[derive(Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Proposal {
    id: String,
    method: Method,
    tool: String,
    criterion: String,
    example: String,
    violation: String,
}

#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Method {
    Test,
    Lint,
    StaticAnalysis,
    Ci,
}

impl Proposal {
    fn description(&self) -> String {
        let method = match self.method {
            Method::Test => "Test",
            Method::Lint => "Règle de lint",
            Method::StaticAnalysis => "Analyse statique",
            Method::Ci => "Étape de CI",
        };
        format!(
            "{method} · {} ({})\nCritère · {}\nExemple conforme · {}\nViolation · {}",
            self.tool, self.id, self.criterion, self.example, self.violation
        )
    }

    fn valid(&self) -> bool {
        valid_id(&self.id)
            && [&self.tool, &self.criterion, &self.example, &self.violation]
                .iter()
                .all(|s| !s.trim().is_empty())
    }
}

pub(crate) struct RuleBook {
    pub source: String,
    pub rules: Vec<Rule>,
    pub warning: Option<&'static str>,
    observations: Vec<Observation>,
}

fn read(path: &Path) -> Option<String> {
    const LIMIT: u64 = 1024 * 1024;
    let meta = fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > LIMIT {
        return None;
    }
    let mut text = String::new();
    fs::File::open(path)
        .ok()?
        .take(LIMIT + 1)
        .read_to_string(&mut text)
        .ok()?;
    (text.len() as u64 <= LIMIT).then_some(text)
}

impl RuleBook {
    pub fn open(path: &Path, report: Option<&Path>) -> Result<Self, &'static str> {
        if path.file_name().is_none_or(|name| name != "AGENTS.md") {
            return Err("Indiquez le chemin du fichier AGENTS.md.");
        }
        let document = read(path)
            .ok_or("AGENTS.md illisible. Vérifiez le chemin, l’UTF-8 et la limite de 1 Mio.")?;
        let mut rules: Vec<_> = document
            .trim_start_matches('\u{feff}')
            .lines()
            .enumerate()
            .filter_map(|(ix, line)| {
                let line = line.trim();
                if line.is_empty() || line.starts_with('#') {
                    return None;
                }
                let text = ["- ", "* ", "+ "]
                    .iter()
                    .find_map(|prefix| line.strip_prefix(prefix))
                    .unwrap_or(line)
                    .trim();
                (!text.is_empty()).then(|| Rule {
                    line: ix + 1,
                    text: text.to_owned(),
                    proposals: BTreeMap::new(),
                })
            })
            .collect();
        if rules.is_empty() {
            return Err("Aucune règle dans ce document.");
        }
        let mut warning = None;
        let mut observations = Vec::new();
        if let Some(report) = report {
            let data = read(report).unwrap_or_default();
            for line in data
                .trim_start_matches('\u{feff}')
                .lines()
                .filter(|line| !line.trim().is_empty())
            {
                if let Ok(entry) = serde_json::from_str::<Observation>(line)
                    && let Ok(ix) = rules.binary_search_by_key(&entry.line, |rule| rule.line)
                    && rules[ix].text == entry.rule
                    && entry.valid()
                {
                    observations.push(entry);
                } else if let Ok(entry) = serde_json::from_str::<Declaration>(line)
                    && let Ok(ix) = rules.binary_search_by_key(&entry.line, |rule| rule.line)
                    && rules[ix].text == entry.rule
                    && entry.proposal.valid()
                    && rules[ix]
                        .proposals
                        .get(&entry.proposal.id)
                        .is_none_or(|p| p == &entry.proposal)
                {
                    rules[ix]
                        .proposals
                        .insert(entry.proposal.id.clone(), entry.proposal);
                } else {
                    warning = Some(
                        "Certaines lignes sont illisibles ou sans attribution. Elles ont été ignorées.",
                    );
                }
            }
            if observations.is_empty() && rules.iter().all(|rule| rule.proposals.is_empty()) {
                warning = Some(
                    "Rapport illisible ou sans entrée exploitable. Vérifiez le chemin et le format JSONL.",
                );
            }
        }
        Ok(Self {
            source: match report {
                Some(file) => format!("{} · {}", path.display(), file.display()),
                None => path.display().to_string(),
            },
            rules,
            warning,
            observations,
        })
    }

    pub fn report_unavailable(&self) -> bool {
        self.warning.is_some()
            && self.observations.is_empty()
            && self.rules.iter().all(|rule| rule.proposals.is_empty())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Observation {
    line: usize,
    rule: String,
    source: String,
    thread: String,
    parent: Option<String>,
    edit: String,
    snapshot: String,
    proof: Proof,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
enum Proof {
    Check {
        id: String,
        status: CheckStatus,
    },
    Transmission {
        context: usize,
    },
    Annotation {
        compliance: Compliance,
        justification: String,
    },
}

fn valid_id(s: &str) -> bool {
    !s.is_empty() && s.trim() == s && !s.contains(char::is_control)
}

impl Observation {
    fn valid(&self) -> bool {
        [&self.source, &self.thread, &self.edit, &self.snapshot]
            .iter()
            .all(|s| valid_id(s))
            && self.parent.as_deref().is_none_or(valid_id)
            && match &self.proof {
                Proof::Check { id, .. } => valid_id(id),
                Proof::Transmission { context } => *context > 0,
                Proof::Annotation { justification, .. } => !justification.trim().is_empty(),
            }
    }
}

pub(crate) fn source(harness: Harness, session: &Session) -> &'static str {
    match (harness, session.origin) {
        (Harness::Copilot, _) => "copilot",
        (_, Origin::Desktop) => "codex_desktop",
        (_, Origin::Cli) => "codex_cli",
        (_, Origin::Agent) => "codex_agent",
        _ => "codex",
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum ResultState {
    Observed(CheckStatus),
    Conflict,
    Absent,
}

#[derive(Default)]
pub(crate) struct Review<'a> {
    pub ambiguous: bool,
    pub snapshot: Option<&'a str>,
    pub transmission: Option<usize>,
    pub annotation: Option<(Compliance, &'a str)>,
    pub conflicting_annotations: bool,
    pub checks: BTreeMap<&'a str, ResultState>,
    pub history: Vec<(&'a str, &'a str, ResultState)>,
}

impl RuleBook {
    pub fn review<'a>(
        &'a self,
        rule: &'a Rule,
        harness: Harness,
        thread: &Session,
        selected: usize,
    ) -> Review<'a> {
        let mut by_edit = BTreeMap::new();
        let mut by_snapshot = BTreeMap::new();
        let mut ambiguous = BTreeSet::new();
        // La correspondance édition ↔ snapshot vaut pour toutes les règles du fil.
        for entry in &self.observations {
            if entry.source != source(harness, thread)
                || entry.thread != thread.id
                || entry.parent != thread.parent_id
            {
                continue;
            }
            let id = entry.edit.as_str();
            if let Some(other) = by_snapshot.insert(&entry.snapshot, id)
                && other != id
            {
                ambiguous.extend([other, id]);
            }
            let (snapshot, proofs) = by_edit
                .entry(id)
                .or_insert_with(|| (entry.snapshot.as_str(), Vec::new()));
            if *snapshot != entry.snapshot {
                ambiguous.insert(id);
            }
            if entry.line == rule.line {
                proofs.push(&entry.proof);
            }
        }
        let mut seen = BTreeSet::new();
        for id in thread.changes.iter().filter_map(|change| change.call_id()) {
            if !seen.insert(id) {
                ambiguous.insert(id);
            }
        }
        let mut review = Review::default();
        for (ix, edit) in thread.changes.iter().enumerate().take(selected + 1) {
            let Some(id) = edit.call_id() else {
                review.ambiguous |= ix == selected;
                continue;
            };
            if ambiguous.contains(id) {
                review.ambiguous = true;
                continue;
            }
            let Some((snapshot, proofs)) = by_edit.remove(id) else {
                continue;
            };
            let mut checks = BTreeMap::new();
            for proof in proofs {
                match proof {
                    Proof::Check { id, status } => {
                        let observed = ResultState::Observed(*status);
                        checks
                            .entry(id.as_str())
                            .and_modify(|previous| {
                                if *previous != observed {
                                    *previous = ResultState::Conflict;
                                }
                            })
                            .or_insert(observed);
                    }
                    Proof::Transmission { context }
                        if ix == selected
                            && edit.context.at_call
                            && edit.context.position == *context =>
                    {
                        review.transmission = Some(*context);
                    }
                    Proof::Annotation {
                        compliance,
                        justification,
                    } if ix == selected => {
                        if let Some((previous, _)) = review.annotation {
                            review.conflicting_annotations |= previous != *compliance;
                        } else {
                            review.annotation = Some((*compliance, justification));
                        }
                    }
                    _ => {}
                }
            }
            if ix == selected {
                review.snapshot = Some(snapshot);
                review.checks = checks;
            } else {
                review.history.extend(
                    checks
                        .into_iter()
                        .map(|(id, status)| (snapshot, id, status)),
                );
            }
        }
        for id in rule.proposals.keys() {
            review.checks.entry(id).or_insert(ResultState::Absent);
        }
        review
    }
}
