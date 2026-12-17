//! Documents de la revue locale. Aucun lien avec l’index.

pub(crate) mod audit;
pub(crate) mod changes;
pub(crate) mod protocol;
pub(crate) mod rules;

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    hash::{DefaultHasher, Hasher},
    io::{self, Read, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

use serde::Deserialize;

use super::{CheckStatus, Compliance};
use crate::imports::{Harness, InstructionFile, Origin, Session};

pub(crate) fn save_state(path: &Path, values: &impl serde::Serialize) -> io::Result<()> {
    fs::create_dir_all(path.parent().unwrap())?;
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temp)?;
    let result = serde_json::to_writer(&mut file, values)
        .map_err(io::Error::other)
        .and_then(|_| file.flush())
        .and_then(|_| fs::rename(&temp, path));
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

pub(crate) struct Rule {
    pub line: usize,
    pub text: String,
    proposals: BTreeMap<String, Proposal>,
}

impl Rule {
    pub fn proposals(&self) -> impl Iterator<Item = &Proposal> {
        self.proposals.values()
    }

    pub fn propose(&mut self, proposal: Proposal) -> Result<(), &'static str> {
        if !proposal.valid() {
            return Err("Indiquez le contrôle, son outil, un critère et deux exemples distincts.");
        }
        if self
            .proposals
            .get(&proposal.id)
            .is_some_and(|p| p != &proposal)
        {
            return Err("Cet identifiant désigne déjà un autre contrôle.");
        }
        self.proposals.insert(proposal.id.clone(), proposal);
        Ok(())
    }

    pub fn is_domain_boundary(&self) -> bool {
        let text = self
            .text
            .trim_end_matches('.')
            .to_lowercase()
            .replace('’', "'");
        matches!(
            text.as_str(),
            "le cœur métier ne doit pas dépendre de l'infrastructure"
                | "le domaine ne doit pas dépendre de l'infrastructure"
                | "interdire au domaine de dépendre de l'infrastructure"
        )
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
pub(crate) struct Proposal {
    pub id: String,
    pub method: Method,
    pub tool: String,
    pub criterion: String,
    pub example: String,
    pub violation: String,
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Method {
    Test,
    Lint,
    StaticAnalysis,
    Ci,
}

impl Proposal {
    fn valid(&self) -> bool {
        valid_id(&self.id)
            && self.example.trim() != self.violation.trim()
            && [&self.tool, &self.criterion, &self.example, &self.violation]
                .iter()
                .all(|s| !s.trim().is_empty())
    }
}

pub(crate) struct RuleBook {
    pub source: String,
    pub path: PathBuf,
    pub rules: Vec<Rule>,
    pub characters: usize,
    pub scope: rules::Scope,
    pub warning: Option<&'static str>,
    report_id: Option<u64>,
    observations: Vec<Observation>,
}

// Le rapport JSONL n’identifie pas le document. Dans une même revue, son
// contenu ne peut servir de preuve pour deux sources, même après renommage.
#[derive(Default)]
pub(crate) struct ReportBindings(BTreeMap<u64, PathBuf>);

impl ReportBindings {
    pub fn accepts(&mut self, book: &RuleBook) -> bool {
        let Some(id) = book.report_id else {
            return true;
        };
        let path = std::path::absolute(&book.path).unwrap_or_else(|_| book.path.clone());
        self.0.entry(id).or_insert_with(|| path.clone()) == &path
    }
}

fn read(path: &Path) -> Option<Vec<u8>> {
    if !path.metadata().ok()?.is_file() {
        return None;
    }
    read_file(fs::File::open(path).ok()?)
}

fn read_file(file: fs::File) -> Option<Vec<u8>> {
    const LIMIT: u64 = 1024 * 1024;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() > LIMIT {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(LIMIT + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= LIMIT).then_some(bytes)
}

impl RuleBook {
    pub fn name(&self) -> &str {
        self.path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
    }

    pub fn open(path: &Path, report: Option<&Path>) -> Result<Self, &'static str> {
        if !matches!(
            path.file_name().and_then(|s| s.to_str()),
            Some("AGENTS.md" | "CLAUDE.md")
        ) {
            return Err("Indiquez le chemin du fichier AGENTS.md ou CLAUDE.md.");
        }
        Self::parse(path, read(path), report)
    }

    pub fn detected(file: &InstructionFile, report: Option<&Path>) -> Result<Self, &'static str> {
        let mut book = Self::parse(&file.path, file.open().and_then(read_file), report)?;
        book.scope = if file.global {
            rules::Scope::Global
        } else {
            rules::Scope::Project
        };
        Ok(book)
    }

    fn parse(
        path: &Path,
        bytes: Option<Vec<u8>>,
        report: Option<&Path>,
    ) -> Result<Self, &'static str> {
        let document = bytes
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .ok_or("Consignes illisibles. Vérifiez le chemin, l’UTF-8 et la limite de 1 Mio.")?;
        let rules: Vec<_> = document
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
        let mut book = Self {
            source: path.display().to_string(),
            path: path.to_owned(),
            rules,
            characters: document.chars().count(),
            scope: rules::Scope::Manual,
            warning: None,
            report_id: None,
            observations: Vec::new(),
        };
        if let Some(report) = report {
            book.source.push_str(&format!(" · {}", report.display()));
            let data = read(report).unwrap_or_default();
            // Une ligne mal encodée ne doit pas invalider les autres observations.
            let data = data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&data);
            for (ix, line) in data.split(|byte| *byte == b'\n').enumerate() {
                if !line.trim_ascii().is_empty() && !book.import_line(line, ix + 1) {
                    book.warning = Some(
                        "Certaines lignes sont illisibles ou sans attribution. Elles ont été ignorées.",
                    );
                }
            }
            if !book.observations.is_empty() {
                let mut hash = DefaultHasher::new();
                hash.write(data);
                book.report_id = Some(hash.finish());
            } else if book.rules.iter().all(|rule| rule.proposals.is_empty()) {
                book.warning = Some(
                    "Rapport illisible ou sans entrée exploitable. Vérifiez le chemin et le format JSONL.",
                );
            }
        }
        Ok(book)
    }

    fn matching_rule(&mut self, line: usize, text: &str) -> Option<&mut Rule> {
        let ix = self
            .rules
            .binary_search_by_key(&line, |rule| rule.line)
            .ok()?;
        self.rules.get_mut(ix).filter(|rule| rule.text == text)
    }

    fn import_line(&mut self, line: &[u8], report_line: usize) -> bool {
        if let Ok(mut entry) = serde_json::from_slice::<Observation>(line)
            && entry.valid()
            && self.matching_rule(entry.line, &entry.rule).is_some()
        {
            entry.report_line = report_line;
            self.observations.push(entry);
            return true;
        }
        if let Ok(entry) = serde_json::from_slice::<Declaration>(line)
            && let Some(rule) = self.matching_rule(entry.line, &entry.rule)
        {
            return rule.propose(entry.proposal).is_ok();
        }
        false
    }

    pub fn report_unavailable(&self) -> bool {
        self.warning.is_some()
            && self.observations.is_empty()
            && self.rules.iter().all(|rule| rule.proposals.is_empty())
    }

    pub fn revises(&self, previous: &Self) -> bool {
        self.path == previous.path
            && (self.rules.len() != previous.rules.len()
                || self
                    .rules
                    .iter()
                    .zip(&previous.rules)
                    .any(|(a, b)| a.line != b.line || a.text != b.text))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Observation {
    #[serde(skip)]
    report_line: usize,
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
    fn applies_to(&self, harness: Harness, thread: &Session) -> bool {
        self.source == source(harness, thread)
            && self.thread == thread.id
            && self.parent == thread.parent_id
    }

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
    match harness {
        Harness::Copilot => "copilot",
        Harness::Claude => "claude",
        Harness::Antigravity => "antigravity",
        Harness::Codex => match session.origin {
            Origin::Desktop => "codex_desktop",
            Origin::Cli => "codex_cli",
            Origin::Agent => "codex_agent",
            _ => "codex",
        },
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
    pub report_lines: Vec<usize>,
    pub checks: BTreeMap<&'a str, ResultState>,
    pub history: Vec<HistoricalCheck<'a>>,
    pub violations: Vec<Violation<'a>>,
}

pub(crate) struct Violation<'a> {
    pub index: usize,
    pub snapshot: &'a str,
    pub justification: &'a str,
}

pub(crate) struct HistoricalCheck<'a> {
    pub index: usize,
    pub snapshot: &'a str,
    pub id: &'a str,
    pub status: ResultState,
}

impl RuleBook {
    pub fn violation_threads(&self, rule: &Rule) -> BTreeSet<&str> {
        self.observations
            .iter()
            .filter(|entry| {
                entry.line == rule.line
                    && matches!(
                        entry.proof,
                        Proof::Annotation {
                            compliance: Compliance::Violation,
                            ..
                        }
                    )
            })
            .map(|entry| entry.thread.as_str())
            .collect()
    }

    pub fn snapshot_edit(
        &self,
        harness: Harness,
        thread: &Session,
        snapshot: &str,
    ) -> Result<Option<&str>, &'static str> {
        let mut edits = self
            .observations
            .iter()
            .filter(|entry| entry.applies_to(harness, thread) && entry.snapshot == snapshot)
            .map(|entry| entry.edit.as_str());
        let first = edits.next();
        if edits.any(|id| Some(id) != first) {
            return Err("Snapshot lié à plusieurs éditions");
        }
        Ok(first)
    }

    pub fn review<'a>(
        &'a self,
        rule: &'a Rule,
        harness: Harness,
        thread: &'a Session,
        selected: usize,
    ) -> Review<'a> {
        self.review_snapshot(rule, harness, thread, selected, None)
    }

    pub fn review_snapshot<'a>(
        &'a self,
        rule: &'a Rule,
        harness: Harness,
        thread: &'a Session,
        selected: usize,
        declared: Option<&'a str>,
    ) -> Review<'a> {
        let mut by_edit = BTreeMap::new();
        let mut by_snapshot = BTreeMap::new();
        let mut ambiguous = BTreeSet::new();
        // Une déclaration du protocole lie deux identifiants sans apporter de résultat.
        if let Some(snapshot) = declared
            && let Some(id) = thread.changes.get(selected).and_then(|edit| edit.call_id())
        {
            by_snapshot.insert(snapshot, id);
            by_edit.insert(id, (snapshot, Vec::new()));
        }
        // La correspondance édition ↔ snapshot vaut pour toutes les règles du fil.
        for entry in &self.observations {
            if !entry.applies_to(harness, thread) {
                continue;
            }
            let id = entry.edit.as_str();
            if let Some(other) = by_snapshot.insert(entry.snapshot.as_str(), id)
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
                proofs.push(entry);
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
            let mut annotation = None;
            let mut conflict = false;
            for entry in proofs {
                match &entry.proof {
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
                    } => {
                        if let Some((previous, _)) = annotation {
                            conflict |= previous != *compliance;
                        } else {
                            annotation = Some((*compliance, justification.as_str()));
                        }
                    }
                    _ => continue,
                }
                if ix == selected {
                    review.report_lines.push(entry.report_line);
                }
            }
            if !conflict && let Some((Compliance::Violation, justification)) = annotation {
                review.violations.push(Violation {
                    index: ix,
                    snapshot,
                    justification,
                });
            }
            if ix == selected {
                review.snapshot = Some(snapshot);
                review.checks = checks;
                review.annotation = annotation;
                review.conflicting_annotations = conflict;
            } else {
                review
                    .history
                    .extend(checks.into_iter().map(|(check, status)| HistoricalCheck {
                        index: ix,
                        snapshot,
                        id: check,
                        status,
                    }));
            }
        }
        for id in rule.proposals.keys() {
            review.checks.entry(id).or_insert(ResultState::Absent);
        }
        review
    }
}
