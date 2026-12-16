use super::{Origin, Session, sources::import_while, time};
use serde_json::Value;
use std::{
    collections::BTreeSet,
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    io,
    path::{Path, PathBuf},
};

const LOG: &str = ".system_generated/logs/transcript.jsonl";

pub(super) fn roots(gemini: &Path) -> [PathBuf; 3] {
    ["antigravity", "antigravity-cli", "antigravity-ide"]
        .map(|name| gemini.join(name).join("brain"))
}

pub(super) fn files(paths: Vec<PathBuf>, warnings: &mut Vec<String>) -> BTreeSet<PathBuf> {
    let mut files = BTreeSet::new();
    for path in paths {
        if !path.is_dir() {
            files.insert(path);
            continue;
        }
        for suffix in [LOG, "logs/transcript.jsonl", "transcript.jsonl"] {
            if let Some(log) = transcript(&path, suffix) {
                files.insert(log);
            }
        }
        for brain in roots(&path).into_iter().chain([path.join("brain"), path]) {
            if !brain.symlink_metadata().is_ok_and(|m| m.is_dir()) {
                continue;
            }
            let Ok(entries) = fs::read_dir(brain) else {
                warnings.push("Dossier Antigravity inaccessible.".into());
                continue;
            };
            for entry in entries.flatten() {
                if entry.file_type().is_ok_and(|kind| kind.is_dir())
                    && let Some(log) = transcript(&entry.path(), LOG)
                {
                    files.insert(log);
                }
            }
        }
    }
    files
}

// La découverte ne doit pas sortir du dossier choisi via un lien intermédiaire.
fn transcript(dir: &Path, suffix: &str) -> Option<PathBuf> {
    let mut path = dir.to_owned();
    for component in Path::new(suffix) {
        path.push(component);
        if path.symlink_metadata().ok()?.is_symlink() {
            return None;
        }
    }
    path.is_file().then_some(path)
}

pub(super) fn conversation_dir(path: &Path) -> Option<&Path> {
    path.ancestors().nth(3).filter(|_| path.ends_with(LOG))
}

fn location(path: &Path) -> (Origin, Option<&str>) {
    let Some(conversation) = conversation_dir(path) else {
        return (Origin::Antigravity, None);
    };
    let brain = conversation.parent().filter(|p| p.ends_with("brain"));
    let origin = match brain
        .and_then(Path::parent)
        .and_then(Path::file_name)
        .and_then(|s| s.to_str())
    {
        Some("antigravity-cli") => Origin::AntigravityCli,
        Some("antigravity-ide") => Origin::AntigravityIde,
        Some("antigravity") => Origin::AntigravityApp,
        _ => Origin::Antigravity,
    };
    (origin, conversation.file_name().and_then(|s| s.to_str()))
}

pub(super) fn is_editor(name: &str) -> bool {
    matches!(
        name,
        "write_to_file" | "replace_file_content" | "multi_replace_file_content"
    )
}

fn target(call: &Value) -> Option<String> {
    let path = call["args"]["TargetFile"].as_str()?;
    // Certaines versions encodent chaque argument dans une chaîne JSON.
    let path = if path.starts_with('"') {
        serde_json::from_str::<String>(path).ok()?
    } else {
        path.to_owned()
    };
    (!path.is_empty()).then_some(path)
}

pub(super) fn read(path: &Path, warnings: &mut Vec<String>) -> io::Result<Option<Session>> {
    let (origin, recorded_id) = location(path);
    let mut session = Session {
        origin,
        native: true,
        ..Session::default()
    };
    let mut identity = recorded_id.map(str::to_owned);
    let mut root = None;
    let mut conflict = false;
    let mut fingerprint = DefaultHasher::new();
    let mut pending = None;
    let mut recognized = false;
    import_while(path, 0, warnings, |event, at| {
        let Some(kind) = event["type"].as_str() else {
            return true;
        };
        for (field, slot) in [
            ("conversationId", &mut identity),
            ("rootConversationId", &mut root),
        ] {
            if let Some(id) = event[field].as_str().filter(|s| !s.is_empty()) {
                if slot.as_deref().is_some_and(|known| known != id) {
                    conflict = true;
                    return false;
                }
                slot.get_or_insert_with(|| id.to_owned());
            }
        }
        event.hash(&mut fingerprint);
        let stamp = event["created_at"].as_str();
        let step = event["step_index"].as_u64();
        let known = matches!(
            kind,
            "USER_INPUT" | "PLANNER_RESPONSE" | "CODE_ACTION" | "RUN_COMMAND" | "GENERIC"
        );
        recognized |= known;
        if known {
            session.record_root(event, super::RootSource::WorkspaceRoot);
        }
        if !known && step.is_none() {
            return true;
        }
        if let Some(utc) = stamp.and_then(time::iso_utc) {
            if session.started_at.is_empty() || utc < session.started_at {
                session.started_at.clone_from(&utc);
            }
            session.record_activity_utc(&utc);
        }
        let model = event["model"].as_str();
        session.stats.record(model);
        let previous = pending.take();
        if kind == "PLANNER_RESPONSE" {
            if let Some(model) = model {
                session.models.insert(model.into());
            }
            let turn = step.map(|s| s.to_string());
            session.stats.begin_turn(turn.as_deref(), stamp);
            session.stats.usage(
                event["input_tokens"].as_u64(),
                event["output_tokens"].as_u64(),
            );
            // Le journal ne précise pas si les valeurs incluent les tokens en cache.
            session.stats.input.partial = true;
            session.stats.output.partial = true;
            if let Some(calls) = event["tool_calls"].as_array() {
                for (i, call) in calls.iter().enumerate() {
                    let Some(name) = call["name"].as_str() else {
                        continue;
                    };
                    let id = format!("{}-{i}", step.unwrap_or(session.stats.records as u64));
                    session.tools.invoked.insert(name.into());
                    session.stats.tool(Some(&id), Some(name), stamp, true, None);
                    if calls.len() == 1
                        && let Some(next) = step.and_then(|s| s.checked_add(1))
                    {
                        let file = is_editor(name).then(|| target(call)).flatten();
                        pending = Some((next, id, name.to_owned(), file));
                    }
                }
            }
        } else if let Some((next, id, tool, file)) = previous
            && step == Some(next)
            && event["source"] == "MODEL"
            && ((kind == "CODE_ACTION" && file.is_some())
                || (kind == "RUN_COMMAND" && tool == "run_command"))
            && matches!(event["status"].as_str(), Some("DONE" | "ERROR"))
        {
            let failed = event["status"] == "ERROR" || !event["error"].is_null();
            session.stats.call(Some(&id), Some(failed));
            if !failed && let Some(path) = file {
                let mut change = super::file_edit(&path);
                change.diff = patch(event, &change.label);
                session.confirm_change(change.at(at), Some(&id), Some(&tool), stamp);
            }
        }
        true
    })?;
    if !recognized || conflict {
        warnings.push("Journal Antigravity illisible ou conversation ambiguë.".into());
        return Ok(None);
    }
    if let Some(root) = root.filter(|id| identity.as_ref().is_some_and(|known| id != known)) {
        session.parent_id = Some(root);
        session.origin = Origin::Agent;
    }
    session.id = identity.unwrap_or_default();
    session.transcript_hash = Some(fingerprint.finish());
    Ok(Some(session))
}

// Une copie sortie de brain/ peut avoir perdu son seul identifiant. Comparer
// les empreintes après restauration, uniquement dans le périmètre courant.
pub(super) fn resolve_copies(sessions: &mut Vec<Session>) {
    let identified: BTreeSet<_> = sessions
        .iter()
        .filter(|s| !s.id.is_empty())
        .filter_map(|s| s.transcript_hash)
        .collect();
    sessions.retain_mut(|session| {
        if session.id.is_empty()
            && let Some(hash) = session.transcript_hash
        {
            if identified.contains(&hash) {
                return false;
            }
            session.id = format!("trace-{hash:016x}");
        }
        true
    });
}

pub(super) fn patch(event: &Value, label: &str) -> Option<String> {
    super::codex::changes::update(label, label, event["diff"].as_str()?)
}
