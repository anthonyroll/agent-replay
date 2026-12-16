pub(super) mod changes;
mod reader;
#[cfg(test)]
mod tests;

use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs, io,
    path::{Path, PathBuf},
};

use super::{
    Library, Origin, Session,
    sources::{import_while, local_path, windows_profile},
};
use reader::Reader;
pub(super) use reader::status_failed;

pub(super) fn profiles() -> impl Iterator<Item = PathBuf> {
    let home = env::var_os("CODEX_HOME")
        .filter(|s| !s.is_empty())
        .map(|s| local_path(&s.to_string_lossy()))
        .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".codex")));
    let windows = env::current_dir()
        .ok()
        .and_then(|cwd| windows_profile(&cwd).map(|p| p.join(".codex")));
    [home, windows].into_iter().flatten()
}

pub(super) fn discover() -> Vec<PathBuf> {
    profiles()
        .flat_map(|home| [home.join("sessions"), home.join("archived_sessions")])
        .filter(|p| p.is_dir())
        .collect()
}

// Limiter la découverte aux dossiers de session et aux niveaux année/mois/jour.
fn list(dir: &Path, depth: u8, files: &mut BTreeSet<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if kind.is_file() && name.starts_with("rollout-") && name.ends_with(".jsonl") {
            files.insert(entry.path());
        } else if kind.is_dir() {
            if depth == 0 && matches!(name.as_ref(), "sessions" | "archived_sessions") {
                list(&entry.path(), 1, files)?;
            } else if depth < 4
                && matches!(name.len(), 2 | 4)
                && name.bytes().all(|c| c.is_ascii_digit())
            {
                list(&entry.path(), depth + 1, files)?;
            }
        }
    }
    Ok(())
}

pub(super) fn files(paths: Vec<PathBuf>, warnings: &mut Vec<String>) -> BTreeSet<PathBuf> {
    let mut files = BTreeSet::new();
    for path in paths {
        if path.is_dir() {
            if let Err(error) = list(&path, 0, &mut files) {
                warnings.push(format!("Dossier Codex inaccessible ({error})."));
            }
        } else {
            files.insert(path);
        }
    }
    files
}

pub(super) fn read(path: &Path, warnings: &mut Vec<String>) -> io::Result<Option<Session>> {
    let mut reader = Reader::default();
    import_while(path, 0, warnings, |record, at| reader.push(record, at))?;
    if reader.ignored {
        return Ok(None);
    }
    let session = reader.finish();
    if session.is_none() {
        warnings.push("Journal Codex sans identifiant de fil unique.".into());
    }
    Ok(session)
}

// Un sous-agent garde son contexte et ses propres modifications. Ne jamais agréger
// les outils ou les diffs des enfants dans les observations de la conversation.
pub(super) fn group_agents(library: &mut Library) {
    let (agents, mut roots): (Vec<_>, Vec<_>) = library
        .sessions
        .drain(..)
        .partition(|s| s.origin == Origin::Agent);
    let mut by_id = BTreeMap::new();
    for (index, root) in roots.iter().enumerate() {
        by_id
            .entry(root.id.clone())
            .and_modify(|slot| *slot = None)
            .or_insert(Some(index));
    }
    // Deux parents déclarés pour le même identifiant rendent aussi la
    // filiation de ses descendants ambiguë. Ne pas choisir le dernier lu.
    let mut parents = BTreeMap::new();
    for agent in &agents {
        let parent = (!by_id.contains_key(&agent.id))
            .then(|| agent.parent_id.clone())
            .flatten();
        parents
            .entry(agent.id.clone())
            .and_modify(|slot| *slot = None)
            .or_insert(parent);
    }
    for agent in agents {
        let mut parent = parents[&agent.id].as_ref();
        let mut seen = BTreeSet::new();
        while let Some(id) = parent
            && let Some(next) = parents.get(id)
        {
            if !seen.insert(id) {
                parent = None;
                break;
            }
            parent = next.as_ref();
        }
        if let Some(index) = parent.and_then(|id| by_id.get(id)).copied().flatten() {
            roots[index].record_activity_utc(&agent.last_event_at);
            roots[index].agents.push(agent);
        } else {
            roots.push(agent);
        }
    }
    roots.sort_by(super::compare_activity);
    library.sessions = roots;
}
