//! Métadonnées de titres relues indépendamment du cache des journaux.
mod antigravity;

use super::{Harness, Origin, Session, codex, index::Kind, sources::Contribution};
use std::{
    fs::File,
    io::Read,
    path::{Component, Path, PathBuf},
};

pub(super) fn apply(harness: Harness, roots: &[PathBuf], parts: &mut [Contribution]) {
    match harness {
        Harness::Codex => return codex::apply_titles(roots, parts),
        Harness::Antigravity => return antigravity::apply(roots, parts),
        Harness::Claude | Harness::Copilot => {}
    }
    for part in parts {
        let ([file], [session]) = (part.files.as_slice(), part.sessions.as_mut_slice()) else {
            continue;
        };
        if !roots.iter().any(|root| {
            file.path
                .strip_prefix(root)
                .is_ok_and(|relative| !relative.components().any(|c| c == Component::ParentDir))
        }) {
            continue;
        }
        match file.kind {
            Kind::Copilot if session.title.is_none() && file.path.ends_with("events.jsonl") => {
                session.title = workspace_title(&file.path, &session.id);
            }
            Kind::Claude if session.origin == Origin::Claude => {
                if let Some(title) = custom_title(&file.path, &session.id) {
                    session.title = Some(title);
                }
            }
            _ => {}
        }
    }
}

fn metadata(path: &Path) -> Option<String> {
    const LIMIT: u64 = 64 * 1024;
    let stat = path.symlink_metadata().ok()?;
    if !stat.is_file() || stat.len() > LIMIT {
        return None;
    }
    let mut content = String::new();
    File::open(path)
        .ok()?
        .take(LIMIT + 1)
        .read_to_string(&mut content)
        .ok()?;
    (content.len() as u64 <= LIMIT).then_some(content)
}

fn custom_title(journal: &Path, id: &str) -> Option<String> {
    // Construire le chemin depuis le fichier découvert, jamais depuis le journal.
    let folder = journal.with_extension("");
    if folder.file_name()?.to_str()? != id || !folder.symlink_metadata().ok()?.is_dir() {
        return None;
    }
    let content = metadata(&folder.join("custom-title.json"))?;
    let data: serde_json::Value = serde_json::from_str(&content).ok()?;
    if data.get("sessionId").is_some_and(|owner| owner != id) {
        return None;
    }
    Session::explicit_title(&data["customTitle"])
}

fn workspace_title(journal: &Path, id: &str) -> Option<String> {
    let content = metadata(&journal.with_file_name("workspace.yaml"))?;
    let (mut owner, mut title) = (None, None);
    for line in content.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let slot = match key {
            "id" => &mut owner,
            "summary" => &mut title,
            _ => continue,
        };
        if slot.is_some() {
            return None;
        }
        *slot = Some(scalar(value.trim())?);
    }
    if owner? != id {
        return None;
    }
    Session::valid_title(&title?)
}

// Copilot écrit des champs simples sur une ligne. Ignorer les formes YAML complexes.
fn scalar(value: &str) -> Option<String> {
    if value.starts_with('"') {
        return serde_json::from_str(value).ok();
    }
    if let Some(quoted) = value.strip_prefix('\'') {
        let inner = quoted.strip_suffix('\'')?;
        return (!inner.replace("''", "").contains('\'')).then(|| inner.replace("''", "'"));
    }
    let value = value
        .split_once(" #")
        .map_or(value, |(text, _)| text.trim_end());
    if value.is_empty()
        || value.starts_with(['#', '!', '&', '*', '[', '{', '|', '>'])
        || matches!(value, "~" | "null" | "Null" | "NULL")
    {
        return None;
    }
    Some(value.to_owned())
}
