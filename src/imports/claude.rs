use super::{Origin, Session, diff, sources::import_while, time};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    fs, io,
    path::{Path, PathBuf},
};

pub(super) fn files(paths: Vec<PathBuf>, warnings: &mut Vec<String>) -> BTreeSet<PathBuf> {
    let mut files = BTreeSet::new();
    for path in paths {
        if !path.is_dir() {
            files.insert(path);
        } else if list(&path, 0, &mut files).is_err() {
            warnings.push("Dossier Claude Code inaccessible.".into());
        }
    }
    files
}

// projects/<projet>/<session>.jsonl et <session>/subagents/agent-*.jsonl.
// Les résultats déportés et les fichiers annexes du projet ne sont pas des journaux.
fn list(dir: &Path, depth: u8, files: &mut BTreeSet<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let kind = entry.file_type()?;
        if kind.is_file() && path.extension().is_some_and(|ext| ext == "jsonl") {
            files.insert(path);
        } else if kind.is_dir() && entry.file_name() != "tool-results" {
            if depth < 2 && entry.file_name() == "subagents" {
                list(&path, 2, files)?;
            } else if depth == 0 {
                list(&path, 1, files)?;
            } else if depth == 1 {
                let agents = path.join("subagents");
                if agents.symlink_metadata().is_ok_and(|m| m.is_dir()) {
                    list(&agents, 2, files)?;
                }
            }
        }
    }
    Ok(())
}

pub(super) fn is_editor(name: &str) -> bool {
    matches!(name, "Edit" | "Write" | "MultiEdit" | "NotebookEdit")
}

pub(super) fn read(path: &Path, warnings: &mut Vec<String>) -> io::Result<Option<Session>> {
    let mut session = Session {
        origin: Origin::Claude,
        native: true,
        ..Session::default()
    };
    let mut edits = BTreeMap::new();
    let mut messages = BTreeSet::new();
    let mut conflict = false;
    let mut custom_titles = BTreeMap::new();
    let mut ai_titles = BTreeMap::new();
    import_while(path, 0, warnings, |event, at| {
        // Le renommage peut précéder le premier événement du fil.
        let title = match event["type"].as_str() {
            Some("custom-title") => Some((&mut custom_titles, "customTitle")),
            Some("ai-title") => Some((&mut ai_titles, "aiTitle")),
            _ => None,
        };
        if let Some((titles, field)) = title {
            if event["isSidechain"] != true
                && let Some(id) = event["sessionId"].as_str()
                && !id.is_empty()
                && (session.id.is_empty() || session.id == id)
                && let Some(title) = Session::explicit_title(&event[field])
            {
                titles.insert(id.to_owned(), title);
            }
            return true;
        }
        let Some(kind @ ("user" | "assistant" | "system")) = event["type"].as_str() else {
            return true;
        };
        let Some(parent) = event["sessionId"].as_str().filter(|s| !s.is_empty()) else {
            return true;
        };
        let child = event["isSidechain"] == true;
        let id = if child {
            let Some(agent) = event["agentId"].as_str().filter(|s| !s.is_empty()) else {
                return true;
            };
            agent
        } else {
            parent
        };
        if session.id.is_empty() {
            session.id = id.into();
            if child {
                session.origin = Origin::Agent;
                session.parent_id = Some(parent.into());
            }
        } else if session.id != id || session.parent_id.as_deref() != child.then_some(parent) {
            conflict = true;
            return false;
        }
        session.record_root(event, super::RootSource::Cwd);
        let stamp = event["timestamp"].as_str();
        if let Some(utc) = stamp.and_then(time::iso_utc) {
            if session.started_at.is_empty() || utc < session.started_at {
                session.started_at.clone_from(&utc);
            }
            session.record_activity_utc(&utc);
        }
        let message = &event["message"];
        let model = message["model"].as_str();
        session.stats.record(model);
        if let Some(model) = model {
            session.models.insert(model.into());
        }
        if kind == "assistant" {
            let id = message["id"].as_str();
            // Une réponse peut être découpée en plusieurs blocs avec les mêmes compteurs.
            if id.is_none_or(|id| messages.insert(id.to_owned())) {
                session.stats.begin_turn(id, stamp);
                let usage = &message["usage"];
                session.stats.input.partial |=
                    ["cache_read_input_tokens", "cache_creation_input_tokens"]
                        .iter()
                        .any(|field| usage[*field].as_u64().is_some_and(|tokens| tokens > 0));
                session.stats.usage(
                    usage["input_tokens"].as_u64(),
                    usage["output_tokens"].as_u64(),
                );
            }
        } else if kind == "system" && event["subtype"] == "compact_boundary" {
            session.stats.compact(stamp);
        }
        let Some(blocks) = message["content"].as_array() else {
            return true;
        };
        for block in blocks {
            if kind == "assistant" && block["type"] == "tool_use" {
                let Some(name) = block["name"].as_str() else {
                    continue;
                };
                let id = block["id"].as_str().filter(|s| !s.is_empty());
                session.tools.invoked.insert(name.into());
                session.stats.tool(id, Some(name), stamp, true, None);
                if let Some(server) = name.strip_prefix("mcp__").and_then(|s| s.split_once("__")) {
                    session.mcp.invoked.insert(server.0.into());
                }
                if name == "Skill"
                    && let Some(skill) = block["input"]["skill"].as_str()
                {
                    session.skills.invoked.insert(skill.into());
                    session.stats.timeline.skill(skill);
                }
                if is_editor(name)
                    && let Some(id) = id
                    && let Some(path) = block["input"]["file_path"]
                        .as_str()
                        .or_else(|| block["input"]["notebook_path"].as_str())
                {
                    edits.insert(id.to_owned(), (name.to_owned(), path.to_owned()));
                }
            } else if kind == "user"
                && block["type"] == "tool_result"
                && let Some(id) = block["tool_use_id"].as_str()
            {
                let failed = match block.get("is_error") {
                    Some(Value::Bool(value)) => *value,
                    None if block["content"].is_string() || block["content"].is_array() => false,
                    _ => {
                        session.stats.incomplete = true;
                        continue;
                    }
                };
                session.stats.call(Some(id), Some(failed));
                if let Some((name, path)) = edits.remove(id)
                    && !failed
                {
                    let result = &event["toolUseResult"];
                    let mut change = super::file_edit(&path);
                    if blocks.len() == 1 && result["filePath"] == path {
                        change.diff = patch(event);
                    }
                    session.confirm_change(change.at(at), Some(id), Some(&name), stamp);
                }
            }
        }
        true
    })?;
    if session.id.is_empty() || conflict {
        warnings.push("Journal Claude Code sans identifiant de fil unique.".into());
        return Ok(None);
    }
    if session.origin == Origin::Claude {
        session.title = custom_titles
            .remove(&session.id)
            .or_else(|| ai_titles.remove(&session.id));
    }
    Ok(Some(session))
}

pub(super) fn patch(event: &Value) -> Option<String> {
    let result = &event["toolUseResult"];
    let path = diff::sanitize_label(result["filePath"].as_str()?);
    let hunks = result["structuredPatch"].as_array()?.as_slice();
    if hunks.is_empty() {
        return None;
    }
    let mut patch = format!("--- {path}\n+++ {path}\n");
    for hunk in hunks {
        writeln!(
            patch,
            "@@ -{},{} +{},{} @@",
            hunk["oldStart"].as_u64()?,
            hunk["oldLines"].as_u64()?,
            hunk["newStart"].as_u64()?,
            hunk["newLines"].as_u64()?
        )
        .ok()?;
        for line in hunk["lines"].as_array()? {
            let line = line.as_str()?;
            if line.contains('\n') {
                return None;
            }
            writeln!(patch, "{line}").ok()?;
        }
    }
    let lines: Vec<_> = patch.lines().collect();
    (diff::hunks_end(&lines, 2)? == lines.len()).then_some(patch)
}
