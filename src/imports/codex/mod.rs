pub(super) mod changes;
mod reader;
#[cfg(test)]
mod tests;

use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::{Path, PathBuf},
};

use super::{
    Library, Origin, Session,
    sources::{Contribution, import_while, read_file},
};
use reader::Reader;
pub(super) use reader::status_failed;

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

pub(super) fn apply_titles(profiles: &[PathBuf], parts: &mut [Contribution]) {
    for profile in profiles {
        let Ok(root) = std::path::absolute(profile) else {
            continue;
        };
        let mut targets = BTreeMap::<_, Vec<_>>::new();
        for part in parts.iter_mut() {
            let [file] = part.files.as_slice() else {
                continue;
            };
            let Ok(relative) = file.path.strip_prefix(&root) else {
                continue;
            };
            if relative
                .components()
                .any(|c| c == std::path::Component::ParentDir)
            {
                continue;
            }
            for session in &mut part.sessions {
                targets
                    .entry(session.id.as_str())
                    .or_default()
                    .push(&mut session.title);
            }
        }
        if targets.is_empty() {
            continue;
        }
        // Codex ajoute chaque renommage en fin de fichier. L’index est facultatif
        // et seule la dernière entrée valide du même fil remplace le titre du journal.
        let _ = read_file(&root.join("session_index.jsonl"), 0, |entry, _| {
            if let Some(id) = entry["id"].as_str()
                && let Some(slots) = targets.get_mut(id)
                && let Some(title) = Session::explicit_title(&entry["thread_name"])
            {
                for slot in slots {
                    **slot = Some(title.clone());
                }
            }
            true
        });
    }
}

// Un sous-agent garde son contexte et ses propres modifications. Ne jamais agréger
// les outils ou les diffs des enfants dans les observations de la conversation.
pub(super) fn group_agents(library: &mut Library) {
    // Un parent absent ou ambigu arrête la branche à son premier fil connu.
    // Ses propres enfants restent rattachés si les deux identités sont uniques.
    let mut counts = BTreeMap::new();
    for session in &library.sessions {
        *counts.entry(session.id.clone()).or_insert(0usize) += 1;
    }
    let (agents, mut roots): (Vec<_>, Vec<_>) = library.sessions.drain(..).partition(|s| {
        s.origin == Origin::Agent
            && counts[&s.id] == 1
            && s.parent_id
                .as_ref()
                .is_some_and(|id| counts.get(id) == Some(&1))
    });
    let by_id: BTreeMap<_, _> = roots
        .iter()
        .enumerate()
        .map(|(index, root)| (root.id.clone(), index))
        .collect();
    let parents: BTreeMap<_, _> = agents
        .iter()
        .filter_map(|s| Some((s.id.clone(), s.parent_id.clone()?)))
        .collect();
    for agent in agents {
        let mut parent = agent.parent_id.as_ref();
        let mut seen = BTreeSet::new();
        while let Some(id) = parent
            && let Some(next) = parents.get(id)
        {
            if !seen.insert(id) {
                parent = None;
                break;
            }
            parent = Some(next);
        }
        if let Some(&index) = parent.and_then(|id| by_id.get(id)) {
            roots[index].record_activity_utc(&agent.last_event_at);
            roots[index].agents.push(agent);
        } else {
            roots.push(agent);
        }
    }
    roots.sort_by(super::compare_activity);
    library.sessions = roots;
}
