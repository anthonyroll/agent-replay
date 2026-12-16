pub(crate) mod activity;
mod antigravity;
mod claude;
mod codex;
mod copilot;
mod costs;
mod diff;
mod diff_stats;
mod edition;
mod index;
mod installations;
mod instructions;
mod otel;
mod profiles;
#[cfg(test)]
mod restart;
#[cfg(test)]
pub(crate) use restart::Fixtures;
mod sources;
pub(crate) mod stats;
mod time;
mod timeline;
mod titles;
mod windows;

use std::collections::{BTreeMap, BTreeSet};

pub(crate) use edition::DiffRequest;
pub(crate) use instructions::{InstructionFile, InstructionRequest};
pub(crate) use profiles::Systems;
pub(crate) use sources::local_path;
pub use sources::{Sources, USAGE};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Harness {
    Copilot,
    Codex,
    Claude,
    Antigravity,
}

impl Harness {
    pub const ALL: [Self; 4] = [Self::Copilot, Self::Codex, Self::Claude, Self::Antigravity];

    pub fn label(self) -> &'static str {
        match self {
            Self::Copilot => "Copilot CLI",
            Self::Codex => "Codex",
            Self::Claude => "Claude Code",
            Self::Antigravity => "Antigravity",
        }
    }
}

#[derive(
    Debug,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Clone,
    Copy,
    serde::Serialize,
    serde::Deserialize,
)]
pub enum Origin {
    #[default]
    Copilot,
    Desktop,
    Cli,
    Codex,
    Claude,
    Antigravity,
    AntigravityApp,
    AntigravityCli,
    AntigravityIde,
    Agent,
}

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Inventory {
    pub available: BTreeSet<String>,
    pub loaded: BTreeSet<String>,
    pub invoked: BTreeSet<String>,
}

#[derive(Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Change {
    identity: Option<edition::Identity>,
    record: Option<edition::Record>,
    pub(crate) context: timeline::EditContext,
    #[serde(skip)]
    pub(super) paths: Vec<String>,
    pub label: String,
    #[serde(skip)]
    pub diff: Option<String>,
    pub partial: bool,
}

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Session {
    #[serde(default)]
    pub(crate) systems: Systems,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) roots: BTreeMap<String, RootSource>,
    #[serde(skip)]
    journal: Option<usize>,
    pub(crate) stats: stats::Statistics,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    transcript_hash: Option<u64>,
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) title: Option<String>,
    pub origin: Origin,
    pub parent_id: Option<String>,
    pub agent_name: Option<String>,
    pub agents: Vec<Session>,
    pub started_at: String,
    last_event_at: String,
    pub models: BTreeSet<String>,
    pub skills: Inventory,
    pub mcp: Inventory,
    pub tools: Inventory,
    pub changes: Vec<Change>,
    pub native: bool,
    pub otel: bool,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub(crate) enum RootSource {
    Cwd,
    GitRoot,
    WorkspaceRoot,
}

impl RootSource {
    pub(crate) fn field(&self) -> &'static str {
        match self {
            Self::Cwd => "cwd",
            Self::GitRoot => "gitRoot",
            Self::WorkspaceRoot => "workspaceRoot",
        }
    }
}

fn file_edit(path: &str) -> Change {
    Change {
        label: diff::sanitize_label(diff::file_name(path)),
        paths: vec![path.into()],
        ..Change::default()
    }
}

impl Inventory {
    fn merge(&mut self, other: Self) {
        self.available.extend(other.available);
        self.loaded.extend(other.loaded);
        self.invoked.extend(other.invoked);
    }
}

impl Session {
    // Comparaison littérale. Ne jamais résoudre le chemin fourni par un journal.
    fn record_root(&mut self, metadata: &serde_json::Value, source: RootSource) {
        let Some(path) = metadata[source.field()].as_str() else {
            return;
        };
        let path = if path.starts_with('/') {
            path
        } else {
            let drive = path.strip_prefix(r"\\?\").unwrap_or(path);
            if !matches!(
                drive.as_bytes(),
                [b'a'..=b'z' | b'A'..=b'Z', b':', b'/' | b'\\', ..]
            ) {
                return;
            }
            drive
        };
        if path.len() <= 4096 && !path.contains(char::is_control) {
            self.roots.insert(path.to_owned(), source);
        }
    }

    // Uniquement depuis les champs de métadonnées reconnus par chaque lecteur.
    fn explicit_title(value: &serde_json::Value) -> Option<String> {
        Self::valid_title(value.as_str()?)
    }

    fn valid_title(title: &str) -> Option<String> {
        let title = title.trim();
        (!title.is_empty() && title.len() <= 1024 && !title.contains(char::is_control))
            .then(|| title.to_owned())
    }

    fn confirm_change(
        &mut self,
        mut change: Change,
        id: Option<&str>,
        tool: Option<&str>,
        stamp: Option<&str>,
    ) {
        change.context = self.stats.edit_context(id, tool, stamp);
        change.identity = Some(change.identify(id, stamp));
        self.changes.push(change);
    }

    pub fn activity_at(&self) -> &str {
        &self.last_event_at
    }

    pub(crate) fn first_activity_at(&self) -> &str {
        std::iter::once(self)
            .chain(&self.agents)
            .filter_map(|s| s.stats.first_observation())
            .min()
            .unwrap_or_default()
    }

    fn record_activity(&mut self, timestamp: &str) {
        if let Some(timestamp) = time::iso_utc(timestamp) {
            self.record_activity_utc(&timestamp);
        }
    }

    fn record_activity_utc(&mut self, timestamp: &str) {
        self.stats.observe_time(timestamp);
        if timestamp > self.last_event_at.as_str() {
            self.last_event_at = timestamp.to_owned();
        }
    }

    pub fn source(&self) -> &'static str {
        match self.origin {
            Origin::Desktop => "Codex Desktop",
            Origin::Cli => "Codex CLI",
            Origin::Codex => "Codex · origine inconnue",
            Origin::Claude => "Claude Code",
            Origin::Antigravity => "Antigravity",
            Origin::AntigravityApp => "Antigravity App",
            Origin::AntigravityCli => "Antigravity CLI",
            Origin::AntigravityIde => "Antigravity IDE",
            Origin::Agent => "Sous-agent",
            Origin::Copilot => match (self.native, self.otel) {
                (true, true) => "Journal + OTel",
                (false, true) => "OpenTelemetry",
                _ => "Journal local",
            },
        }
    }

    fn merge(&mut self, mut other: Self) {
        self.systems = self.systems.union(other.systems);
        self.roots.append(&mut other.roots);
        if self.title.is_none() || other.title.is_some() && other.last_event_at > self.last_event_at
        {
            self.title = other.title.take();
        }
        // Le journal le plus fourni en événements n'est pas forcément celui
        // qui atteste le plus d'éditions. Garder les mesures avec ces dernières.
        let take_changes =
            other.native && (!self.native || other.changes.len() > self.changes.len());
        let files = if take_changes {
            other.stats.files
        } else {
            self.stats.files
        };
        match (self.native, other.native) {
            // Le lecteur OTel rattache les mesures directement au fil. Il reste à
            // fusionner les inventaires et la plage de temps de chaque span.
            (false, false) => self.stats.include_start(&other.stats),
            (true, false) => self.stats.supplement(other.stats),
            (false, true) => {
                other.stats.supplement(std::mem::take(&mut self.stats));
                self.stats = other.stats;
            }
            (true, true) => {
                if other.stats.records > self.stats.records {
                    self.stats = other.stats;
                }
            }
        }
        for agent in other.agents {
            if let Some(previous) = self.agents.iter_mut().find(|a| a.id == agent.id) {
                previous.merge(agent);
            } else {
                self.agents.push(agent);
            }
        }
        self.otel |= other.otel;
        self.record_activity_utc(&other.last_event_at);
        if !other.started_at.is_empty()
            && (self.started_at.is_empty()
                || other.native
                || (!self.native && other.started_at < self.started_at))
        {
            self.started_at = other.started_at;
        }
        self.models.extend(other.models);
        self.skills.merge(other.skills);
        self.tools.merge(other.tools);
        self.mcp.merge(other.mcp);
        // Une session peut être copiée entre les profils Windows et Ubuntu.
        // Garder un seul journal de modifications, sans compter les spans comme des éditions.
        if take_changes {
            self.journal = other.journal;
            self.changes = other.changes;
        }
        self.stats.files = files;
        self.native |= other.native;
    }

    fn prepare(&mut self) {
        self.stats.prepare(&mut self.changes);
        for agent in &mut self.agents {
            agent.prepare();
        }
    }

    fn set_system(&mut self, system: Systems) {
        self.systems = system;
        for agent in &mut self.agents {
            agent.set_system(system);
        }
    }

    fn finish_statistics(&mut self) {
        if !self.agents.is_empty() {
            self.stats.restore_own_usage();
        }
        self.stats.finish(&self.last_event_at);
        for agent in &mut self.agents {
            agent.finish_statistics();
            if agent.last_event_at > self.last_event_at {
                self.last_event_at.clone_from(&agent.last_event_at);
            }
        }
    }

    fn mark_incomplete(&mut self) {
        self.stats.incomplete = true;
        for agent in &mut self.agents {
            agent.mark_incomplete();
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum CacheStatus {
    #[default]
    Skipped,
    Created,
    Restored,
    Updated,
    RebuiltIncompatible,
    RebuiltDamaged,
    Unavailable,
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct Library {
    #[serde(skip)]
    pub(crate) cache: CacheStatus,
    #[serde(skip)]
    pub(crate) installed: Option<Systems>,
    #[serde(skip)]
    pub(crate) journals: Option<Systems>,
    #[serde(skip)]
    pub(crate) windows_unavailable: bool,
    files: Vec<index::Source>,
    pub sessions: Vec<Session>,
    pub warnings: Vec<String>,
}

impl Library {
    fn collect(sessions: impl IntoIterator<Item = Session>, warnings: Vec<String>) -> Self {
        let mut by_id = BTreeMap::<_, Session>::new();
        for mut session in sessions {
            if let Some(start) = time::iso_utc(&session.started_at) {
                session.record_activity_utc(&start);
            }
            let origin = match session.origin {
                Origin::AntigravityApp | Origin::AntigravityCli | Origin::AntigravityIde => {
                    Origin::Antigravity
                }
                origin => origin,
            };
            let key = (origin, session.id.clone(), session.parent_id.clone());
            if let Some(previous) = by_id.get_mut(&key) {
                if origin == Origin::Antigravity && previous.origin != session.origin {
                    previous.origin = Origin::Antigravity;
                }
                previous.merge(session);
            } else {
                by_id.insert(key, session);
            }
        }
        let mut sessions: Vec<_> = by_id.into_values().collect();
        for session in &mut sessions {
            session.finish_statistics();
        }
        sessions.sort_by(compare_activity);
        Self {
            sessions,
            warnings,
            ..Self::default()
        }
    }

    pub fn latest_index(&self) -> Option<usize> {
        // Les lecteurs classent déjà les sessions par activité décroissante.
        let mut main = self
            .sessions
            .iter()
            .enumerate()
            .filter(|(_, s)| s.origin != Origin::Agent);
        let (index, first) = main.next()?;
        (!first.last_event_at.is_empty() || main.next().is_none()).then_some(index)
    }
}

fn compare_activity(a: &Session, b: &Session) -> std::cmp::Ordering {
    b.last_event_at
        .cmp(&a.last_event_at)
        .then_with(|| a.id.cmp(&b.id))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dated(id: &str, start: &str, activity: &str, origin: Origin) -> Session {
        let mut session = Session {
            id: id.into(),
            origin,
            started_at: start.into(),
            ..Session::default()
        };
        session.record_activity(activity);
        session
    }

    #[test]
    fn latest_index_and_sort_use_activity_without_rewriting_start() {
        let library = Library::collect(
            [
                dated(
                    "started-later",
                    "2026-12-10T10:00:00Z",
                    "2026-12-10T10:15:00Z",
                    Origin::Copilot,
                ),
                dated(
                    "active-later",
                    "2026-12-10T09:00:00Z",
                    "2026-12-10T10:30:00Z",
                    Origin::Copilot,
                ),
            ],
            Vec::new(),
        );
        assert_eq!(library.sessions[0].id, "active-later");
        assert_eq!(library.sessions[0].started_at, "2026-12-10T09:00:00Z");
        assert_eq!(library.latest_index(), Some(0));
    }

    #[test]
    fn latest_index_skips_agents_and_breaks_ties_by_id() {
        let undated = Library::collect(
            [
                Session {
                    id: "a".into(),
                    ..Session::default()
                },
                Session {
                    id: "b".into(),
                    ..Session::default()
                },
            ],
            Vec::new(),
        );
        assert_eq!(undated.latest_index(), None);
        let single = Library::collect(
            [Session {
                id: "only".into(),
                ..Session::default()
            }],
            Vec::new(),
        );
        assert_eq!(single.latest_index(), Some(0));

        let one_dated = Library::collect(
            [
                Session {
                    id: "unknown".into(),
                    ..Session::default()
                },
                dated("known", "", "2026-12-10T10:00:00Z", Origin::Cli),
            ],
            Vec::new(),
        );
        assert_eq!(one_dated.latest_index(), Some(0));

        let tied = Library::collect(
            [
                dated("a", "", "2026-12-10T10:00:00Z", Origin::Desktop),
                dated("b", "", "2026-12-10T10:00:00Z", Origin::Cli),
                dated("agent", "", "2026-12-10T11:00:00Z", Origin::Agent),
            ],
            Vec::new(),
        );
        assert_eq!(tied.sessions[tied.latest_index().unwrap()].id, "a");
        let orphan = Library::collect(
            [dated("agent", "", "2026-12-10T11:00:00Z", Origin::Agent)],
            Vec::new(),
        );
        assert_eq!(orphan.latest_index(), None);
    }

    #[test]
    fn activity_falls_back_to_start_or_empty() {
        assert_eq!(Session::default().activity_at(), "");
        let session = Session {
            started_at: "2026-12-10T09:00:00Z".into(),
            ..Session::default()
        };
        let invalid = Session {
            id: "bad".into(),
            started_at: "2026-12-40T12:15:00Z".into(),
            ..Session::default()
        };
        let lib = Library::collect([invalid, session], Vec::new());
        assert_eq!(
            lib.sessions[0].activity_at(),
            "2026-12-10T09:00:00.000000000Z"
        );
        assert_eq!(lib.sessions[1].activity_at(), "");
    }

    #[test]
    fn merge_keeps_start_and_takes_the_latest_activity() {
        let mut first = dated(
            "same",
            "2026-12-10T09:00:00Z",
            "2026-12-10T10:00:00Z",
            Origin::Copilot,
        );
        first.native = true;
        let mut other = dated(
            "same",
            "2026-12-10T08:00:00Z",
            "2026-12-10T11:05:00+01:00",
            Origin::Copilot,
        );
        other.native = false;
        let library = Library::collect([first, other], Vec::new());
        assert_eq!(library.sessions[0].started_at, "2026-12-10T09:00:00Z");
        assert_eq!(
            library.sessions[0].activity_at(),
            "2026-12-10T10:05:00.000000000Z"
        );
    }
}
