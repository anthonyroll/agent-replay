//! État de travail local. Le journal reste la seule source des faits.
mod detection;
#[cfg(test)]
pub(crate) mod tests;

use super::{Event, Trace};
use crate::imports::{Harness, Origin, Session};
use crate::model::local::save_state;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    io::{self, Read},
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Hook {
    PostToolUse,
    PostToolUseFailure,
    UserPromptSubmit,
}

impl Hook {
    pub const ALL: [Self; 3] = [
        Self::PostToolUse,
        Self::PostToolUseFailure,
        Self::UserPromptSubmit,
    ];

    pub fn description(self) -> &'static str {
        match self {
            Self::PostToolUse => "Éditions, inversions et reprises de sous-agent",
            Self::PostToolUseFailure => "Échecs identiques ou après compactage",
            Self::UserPromptSubmit => "Demandes répétées",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Window {
    project: String,
    hook: Hook,
    start: u64,
    end: Option<u64>,
    removed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum State {
    Off,
    Active,
    Paused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Choice {
    Confirm,
    Dismiss,
    Manual,
}

impl Choice {
    pub fn label(self) -> &'static str {
        match self {
            Self::Confirm => "Confirmé manuellement",
            Self::Dismiss => "Écarté manuellement",
            Self::Manual => "Marquage manuel",
        }
    }
}

#[derive(Debug)]
pub(crate) struct Marker {
    pub reason: &'static str,
    pub events: Vec<usize>,
    pub choice: Option<Choice>,
    pub key: u64,
}

#[derive(Debug)]
pub(crate) struct Coverage {
    pub hook: Hook,
    pub first: u64,
    pub last: u64,
    pub count: usize,
}

#[derive(Default, Debug)]
pub(crate) struct Review {
    pub markers: Vec<Marker>,
    pub coverage: BTreeMap<u64, Coverage>,
    pub incomplete: bool,
    pub total: Option<(u64, u8)>,
    windows: Vec<Window>,
}

impl Review {
    pub fn state(&self, hook: Hook) -> State {
        match self.windows.iter().rev().find(|w| w.hook == hook) {
            None => State::Off,
            Some(w) if w.removed => State::Off,
            Some(w) if w.end.is_some() => State::Paused,
            Some(_) => State::Active,
        }
    }
}

fn hash(value: impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    value.hash(&mut h);
    h.finish()
}

#[derive(Clone)]
pub(crate) struct Profile {
    dir: PathBuf,
    pub project: Option<String>,
    session: String,
    agents: Vec<(String, bool)>,
    notes: PathBuf,
}

fn identifier(s: &str) -> bool {
    (1..=128).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

fn bytes(path: &Path, limit: u64) -> io::Result<Vec<u8>> {
    match path.symlink_metadata() {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Ok(meta) if meta.is_file() && meta.len() <= limit => {}
        _ => return Err(io::ErrorKind::InvalidData.into()),
    }
    let mut data = Vec::new();
    fs::File::open(path)?
        .take(limit + 1)
        .read_to_end(&mut data)?;
    if data.len() as u64 > limit {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(data)
}

fn load<T: serde::de::DeserializeOwned + Default>(path: &Path) -> io::Result<T> {
    let data = bytes(path, 1024 * 1024)?;
    if data.is_empty() {
        Ok(T::default())
    } else {
        Ok(serde_json::from_slice(&data)?)
    }
}

fn now() -> u64 {
    jiff::Timestamp::now().as_nanosecond() as u64
}

impl Profile {
    pub fn new(preferences: Option<&Path>, harness: Harness, root: &Session) -> Option<Self> {
        let dir = preferences?.with_file_name("hooks");
        // Jamais de rattachement manuel ni d'élargissement aux autres worktrees.
        let project = (harness == Harness::Claude
            && root.origin == Origin::Claude
            && root.native
            && root.roots.len() == 1
            && identifier(&root.id)
            && root.roots.keys().all(|p| p.starts_with('/')))
        .then(|| root.roots.keys().next().unwrap().clone());
        let identity = hash((
            harness.label(),
            root.origin as u8,
            &root.id,
            &root.parent_id,
            root.roots.keys().collect::<Vec<_>>(),
        ));
        Some(Self {
            notes: dir.join(format!("annotations-{identity:016x}.json")),
            dir,
            project,
            session: root.id.clone(),
            agents: root
                .agents
                .iter()
                .map(|a| {
                    (
                        a.id.clone(),
                        a.parent_id.as_ref() == Some(&root.id)
                            && a.roots.keys().eq(root.roots.keys()),
                    )
                })
                .collect(),
        })
    }

    fn config(&self) -> PathBuf {
        self.dir.join("claude.json")
    }

    pub fn configure(&self, hook: Hook, state: State) -> io::Result<()> {
        self.configure_at(hook, state, now())
    }

    fn configure_at(&self, hook: Hook, state: State, at: u64) -> io::Result<()> {
        let project = self.project.as_ref().ok_or(io::ErrorKind::InvalidInput)?;
        let mut windows: Vec<Window> = load(&self.config())?;
        let current = windows
            .iter_mut()
            .rev()
            .find(|w| &w.project == project && w.hook == hook);
        if state == State::Active {
            if current.is_some_and(|w| w.end.is_none()) {
                return Ok(());
            }
            if windows
                .iter()
                .any(|w| w.start >= at || w.end.is_some_and(|end| end > at))
            {
                return Err(io::ErrorKind::InvalidData.into());
            }
            windows.push(Window {
                project: project.clone(),
                hook,
                start: at,
                end: None,
                removed: false,
            });
        } else if let Some(window) = current {
            window.end.get_or_insert(at);
            window.removed = state == State::Off;
        }
        save_state(&self.config(), &windows)
    }

    fn event_key(&self, event: &Event) -> u64 {
        let fact = event.fact.as_deref();
        hash((
            event.agent.map(|i| &self.agents[i].0),
            event.at,
            event.position,
            event.track as usize,
            fact.map(|f| (f.ordinal, &f.technical_id)),
        ))
    }

    pub fn annotate(&self, key: u64, choice: Option<Choice>) -> io::Result<()> {
        let mut notes: BTreeMap<u64, Choice> = load(&self.notes)?;
        if let Some(choice) = choice {
            notes.insert(key, choice);
        } else {
            notes.remove(&key);
        }
        save_state(&self.notes, &notes)
    }

    pub fn manual_key(&self, event: &Event) -> u64 {
        hash(("manual", self.event_key(event)))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    #[serde(skip)]
    start: u64,
    #[serde(skip)]
    until: u64,
    at: u64,
    hook: Hook,
    tool: Option<String>,
}

#[derive(Default)]
pub(super) struct Input {
    profile: Option<Profile>,
    review: Review,
    records: HashMap<String, Vec<Record>>,
    prompts: Vec<Record>,
    patches: HashMap<(Option<usize>, usize), serde_json::Value>,
    unbound: HashSet<(Option<usize>, usize)>,
}

impl Input {
    pub(super) fn open(profile: Option<Profile>) -> Self {
        let mut input = Self::default();
        if let Some(profile) = profile {
            if let Some(project) = &profile.project
                && input.read_windows(&profile, project).is_err()
            {
                input.review.incomplete = true;
            }
            input.profile = Some(profile);
        }
        input
    }

    fn read_windows(&mut self, profile: &Profile, project: &str) -> io::Result<()> {
        let windows: Vec<Window> = load(&profile.config())?;
        // Le début de période identifie le fichier, même si deux projets
        // déclarent le même identifiant de session.
        let mut starts = HashSet::new();
        if windows.iter().any(|w| !starts.insert(w.start)) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut budget = 16_u64 * 1024 * 1024;
        for w in windows.into_iter().rev().filter(|w| w.project == project) {
            let path = profile
                .dir
                .join(format!("{}-{}.jsonl", w.start, profile.session));
            if let Ok(data) = bytes(&path, budget.min(4 * 1024 * 1024)) {
                budget -= data.len() as u64;
                self.ingest(&w, &data);
            } else {
                self.review.incomplete = true;
            }
            self.review.windows.push(w);
        }
        self.review.windows.reverse();
        Ok(())
    }

    fn ingest(&mut self, w: &Window, data: &[u8]) {
        let until = w.end.unwrap_or_else(now);
        for line in data.split(|b| *b == b'\n').filter(|l| !l.is_empty()) {
            let Ok(mut r) = serde_json::from_slice::<Record>(line) else {
                self.review.incomplete = true;
                continue;
            };
            if r.hook != w.hook || !(w.start..until).contains(&r.at) {
                continue;
            }
            r.start = w.start;
            r.until = until;
            match (&r.tool, r.hook) {
                (None, Hook::UserPromptSubmit) => self.prompts.push(r),
                (Some(id), hook) if hook != Hook::UserPromptSubmit && identifier(id) => {
                    self.records.entry(id.clone()).or_default().push(r);
                }
                _ => self.review.incomplete = true,
            }
        }
    }

    pub(super) fn capture(
        &mut self,
        agent: Option<usize>,
        position: usize,
        event: &serde_json::Value,
    ) {
        if self.records.is_empty() && self.prompts.is_empty() {
            return;
        }
        let Some(profile) = &self.profile else { return };
        if matches!(
            event["type"].as_str(),
            Some("assistant" | "user" | "system")
        ) && (event["sessionId"].as_str() != Some(profile.session.as_str())
            || event["cwd"]
                .as_str()
                .is_some_and(|p| Some(p) != profile.project.as_deref()))
        {
            self.unbound.insert((agent, position));
            self.review.incomplete = true;
            return;
        }
        let Some([result]) = event["message"]["content"].as_array().map(Vec::as_slice) else {
            return;
        };
        if let Some(id) = result["tool_use_id"].as_str()
            && self.records.contains_key(id)
            && crate::imports::claude::patch(event).is_some()
        {
            let result = &event["toolUseResult"];
            self.patches.insert(
                (agent, position),
                serde_json::json!({
                    "filePath": result["filePath"], "structuredPatch": result["structuredPatch"],
                }),
            );
        }
    }
}
