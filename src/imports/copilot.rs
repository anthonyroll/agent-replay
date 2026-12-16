use std::collections::{BTreeSet, HashMap, HashSet};

use serde_json::Value;

use super::{
    Change, Origin, RootSource, Session,
    diff::{file_name, hunks_end, sanitize_label},
};

#[derive(Default)]
pub(super) struct Reader {
    session: Option<Session>,
    event_ids: HashSet<String>,
    editing: HashMap<(String, String), String>,
    renames: HashMap<(String, String), String>,
    completed: HashSet<(String, String)>,
    conflicting_ids: bool,
}

impl Reader {
    pub(super) fn push(&mut self, record: &Value, at: super::edition::Record) {
        let Some(event) = record["type"].as_str() else {
            return;
        };
        let data = &record["data"];
        if event == "session.start" {
            let Some(id) = text(&data["sessionId"]) else {
                return;
            };
            let context = &data["context"];
            let (metadata, root) = if context.get("gitRoot").is_some_and(|v| !v.is_null()) {
                (context, RootSource::GitRoot)
            } else {
                (
                    if context.get("cwd").is_some() {
                        context
                    } else {
                        data
                    },
                    RootSource::Cwd,
                )
            };
            if let Some(session) = &mut self.session {
                self.conflicting_ids |= session.id != id;
                session.record_root(metadata, root);
                for stamp in [text(&record["timestamp"]), text(&data["startTime"])]
                    .into_iter()
                    .flatten()
                {
                    session.record_activity(stamp);
                }
                return;
            }
            let started_at = text(&data["startTime"])
                .or_else(|| text(&record["timestamp"]))
                .unwrap_or_default();
            let mut session = Session {
                id: id.into(),
                title: Session::explicit_title(&data["title"]),
                started_at: started_at.into(),
                native: true,
                ..Default::default()
            };
            session.record_root(metadata, root);
            session.record_activity(started_at);
            if let Some(stamp) = text(&record["timestamp"]) {
                session.record_activity(stamp);
            }
            add(&mut session.models, &data["selectedModel"]);
            session.stats.record(text(&data["selectedModel"]));
            self.session = Some(session);
            return;
        }

        let Some(session) = self.session.as_mut() else {
            return;
        };
        if event == "session.title_changed"
            && data.get("sessionId").is_some_and(|id| id != &session.id)
        {
            return;
        }
        if let Some(id) = text(&record["id"])
            && !self.event_ids.insert(id.into())
        {
            return;
        }
        // Les événements d’un agent Copilot sont intercalés dans le journal parent.
        let session = if let Some(id) = text(&record["agentId"]) {
            let index = session
                .agents
                .iter()
                .position(|a| a.id == id)
                .unwrap_or_else(|| {
                    session.agents.push(Session {
                        id: id.into(),
                        origin: Origin::Agent,
                        parent_id: Some(session.id.clone()),
                        started_at: text(&record["timestamp"]).unwrap_or_default().into(),
                        native: true,
                        ..Session::default()
                    });
                    session.agents.len() - 1
                });
            &mut session.agents[index]
        } else {
            session
        };
        for timestamp in [text(&record["timestamp"]), text(&data["timestamp"])]
            .into_iter()
            .flatten()
        {
            session.record_activity(timestamp);
        }
        let model = match event {
            "session.model_change" => text(&data["newModel"]),
            "assistant.message"
            | "assistant.usage"
            | "assistant.turn_start"
            | "session.compaction_start"
            | "session.compaction_complete" => text(&data["model"]),
            _ => None,
        };
        session.stats.record(model);
        if let Some(model) = model {
            session.models.insert(model.to_owned());
        }
        let stamp = text(&record["timestamp"]).or_else(|| text(&data["timestamp"]));
        match event {
            "session.title_changed" => {
                if let Some(title) = Session::explicit_title(&data["title"]) {
                    session.title = Some(title);
                }
            }
            "assistant.turn_start" => session.stats.begin_turn(text(&data["turnId"]), stamp),
            "assistant.turn_end" => session.stats.end_turn(text(&data["turnId"]), stamp),
            "session.usage_info" => {
                session.stats.timeline.context_tokens = data["currentTokens"].as_u64()
            }
            "assistant.usage" => {
                session
                    .stats
                    .usage(data["inputTokens"].as_u64(), data["outputTokens"].as_u64());
                session.stats.costs.billing(data["billedTokens"].as_u64());
            }
            "session.shutdown" => {
                // Certains journaux ne conservent que le cumul de fin de session.
                if let Some(models) = data["modelMetrics"].as_object().filter(|m| !m.is_empty()) {
                    let sum = |field: &str| {
                        models.values().try_fold(0u64, |sum, entry| {
                            sum.checked_add(entry["usage"][field].as_u64()?)
                        })
                    };
                    let input = sum("inputTokens");
                    let output = sum("outputTokens");
                    if input.is_some() || output.is_some() {
                        session.models.extend(models.keys().cloned());
                        session.stats.shutdown_usage(input, output);
                    }
                }
            }
            "session.error" => session.stats.error(),
            "session.compaction_start" => {
                session.stats.compact(stamp);
                let marker = session.stats.compactions.last_mut().unwrap();
                marker.status = "Fin inconnue".into();
                marker.before = data["preCompactionTokens"].as_u64();
            }
            "session.compaction_complete" => {
                let pending = if session
                    .stats
                    .compactions
                    .last()
                    .is_some_and(|c| c.status == "Fin inconnue")
                {
                    session.stats.compactions.pop()
                } else {
                    None
                };
                session.stats.compact(stamp);
                let marker = session.stats.compactions.last_mut().unwrap();
                marker.read_volumes(data);
                if let Some(start) = pending {
                    marker.before = marker.before.or(start.before);
                    marker.timestamp = marker.timestamp.take().or(start.timestamp);
                }
                let usage = &data["compactionTokensUsed"];
                session.stats.costs.compact.record(
                    super::costs::token_sum(usage["input"].as_u64(), usage["output"].as_u64()),
                    None,
                );
                if data["success"] == false {
                    marker.status = "Échec".into();
                    session.stats.error();
                } else {
                    session.stats.timeline.context_tokens = marker.after;
                }
            }
            "session.tool_baseline" => add_names(&mut session.tools.available, &data["tools"]),
            "session.skills_loaded" => add_names(&mut session.skills.available, &data["skills"]),
            "skill.invoked" => {
                if data["trigger"] == "context-load" {
                    add(&mut session.skills.loaded, &data["name"]);
                } else {
                    add(&mut session.skills.invoked, &data["name"]);
                    if let Some(name) = text(&data["name"]) {
                        session.stats.timeline.skill(name);
                    }
                }
                session.stats.costs.skills.record(
                    data["tokenCount"].as_u64(),
                    data["content"].as_str().map(|s| s.len() as u64),
                );
            }
            "session.mcp_servers_loaded" => add_names(&mut session.mcp.available, &data["servers"]),
            "session.mcp_server_tools_loaded" => add(&mut session.mcp.loaded, &data["serverName"]),
            "tool.execution_start" => {
                session.stats.copilot_call(
                    text(&data["toolCallId"]),
                    text(&data["toolName"]),
                    stamp,
                );
                let Some(tool) = text(&data["toolName"]) else {
                    return;
                };
                session.tools.invoked.insert(tool.into());
                if let Some(server) =
                    text(&data["mcpConfigServerName"]).or_else(|| text(&data["mcpServerName"]))
                {
                    let name = text(&data["mcpToolName"]).unwrap_or(tool);
                    session.mcp.invoked.insert(format!("{server}/{name}"));
                } else if tool == "rename_session"
                    && data.get("sessionId").is_none_or(|id| id == &session.id)
                    && let Some(id) = text(&data["toolCallId"])
                    && let Some(title) = Session::explicit_title(&data["arguments"]["title"])
                {
                    self.renames.insert((session.id.clone(), id.into()), title);
                } else if matches!(
                    tool,
                    "apply_patch" | "edit" | "create" | "write_file" | "edit_file" | "multi_edit"
                ) && let Some(id) = text(&data["toolCallId"])
                {
                    self.editing
                        .insert((session.id.clone(), id.into()), tool.into());
                }
            }
            "tool.execution_complete" => {
                let id = text(&data["toolCallId"]);
                let failed = data["success"].as_bool().map(|success| !success);
                let tool = if let Some(id) = id {
                    let key = (session.id.clone(), id.into());
                    if !self.completed.insert(key.clone()) {
                        return;
                    }
                    if let Some(title) = self.renames.remove(&key)
                        && failed == Some(false)
                        && data.get("sessionId").is_none_or(|id| id == &session.id)
                    {
                        session.title = Some(title);
                    }
                    session.stats.tool(
                        Some(id),
                        self.editing
                            .get(&key)
                            .map(String::as_str)
                            .or_else(|| text(&data["toolName"])),
                        stamp,
                        false,
                        failed,
                    );
                    self.editing.remove(&key)
                } else {
                    // Sans identifiant, la fin peut aussi correspondre à un début déjà compté.
                    session.stats.calls.partial = true;
                    if failed == Some(true) {
                        session.stats.error();
                    }
                    None
                };
                let content = data["result"]["content"]
                    .as_str()
                    .or_else(|| data["result"]["detailedContent"].as_str());
                session.stats.costs.output(id, data, content);
                if let Some(change) = change(data, tool.clone()) {
                    session.confirm_change(
                        change.at(at),
                        id,
                        tool.as_deref().or_else(|| text(&data["toolName"])),
                        stamp,
                    );
                } else if let Some(id) = id {
                    session.stats.discard_call(id);
                }
            }
            _ => {}
        }
    }

    pub(super) fn finish(self) -> Option<Session> {
        self.session.filter(|_| !self.conflicting_ids)
    }
}

fn text(value: &Value) -> Option<&str> {
    value.as_str().map(str::trim).filter(|s| !s.is_empty())
}

fn add(set: &mut BTreeSet<String>, value: &Value) {
    if let Some(value) = text(value) {
        set.insert(value.into());
    }
}

fn add_names(set: &mut BTreeSet<String>, entries: &Value) {
    for entry in entries.as_array().into_iter().flatten() {
        add(set, &entry["name"]);
    }
}

pub(super) fn change(data: &Value, tool: Option<String>) -> Option<Change> {
    // Une opération partiellement échouée peut avoir déjà modifié certains fichiers.
    let edits = data["fileEdits"].as_array();
    let files: Vec<_> = edits
        .into_iter()
        .flatten()
        .filter_map(|edit| text(&edit["path"]))
        .map(file_name)
        .filter(|name| !name.is_empty())
        .collect();
    let label = if !files.is_empty() {
        sanitize_label(&files.join(", "))
    } else if edits.is_none() && data["success"] == true {
        tool?
    } else {
        return None;
    };
    let diffs = data["result"]["detailedContent"]
        .as_str()
        .map(extract_diffs)
        .unwrap_or_default();
    if files.is_empty() && diffs.is_empty() {
        return None;
    }
    Some(Change {
        paths: edits
            .into_iter()
            .flatten()
            .filter_map(|edit| text(&edit["path"]))
            .map(str::to_owned)
            .collect(),
        label,
        partial: !diffs.is_empty() && diffs.len() < files.len(),
        diff: (!diffs.is_empty()).then(|| diffs.join("\n")),
        ..Change::default()
    })
}

fn extract_diffs(content: &str) -> Vec<String> {
    let lines: Vec<&str> = content.lines().collect();
    let mut diffs = Vec::new();
    let mut index = 0;
    while index < lines.len() {
        let start = index;
        if lines[index].starts_with("diff --git ") {
            index += 1;
            while lines.get(index).is_some_and(|line| is_git_metadata(line)) {
                index += 1;
            }
        }
        if !lines.get(index).is_some_and(|l| l.starts_with("--- "))
            || !lines.get(index + 1).is_some_and(|l| l.starts_with("+++ "))
        {
            index = index.max(start + 1);
            continue;
        }
        index += 2;
        let headers_end = index;
        // Copilot ajoute un marqueur interne aux créations et suppressions.
        if lines.get(index).is_some_and(|l| l.starts_with("copilot:")) {
            index += 1;
        }
        if let Some(end) = hunks_end(&lines, index) {
            diffs.push(format!(
                "{}\n{}\n",
                lines[start..headers_end].join("\n"),
                lines[index..end].join("\n")
            ));
            index = end;
        }
    }
    diffs
}

fn is_git_metadata(line: &str) -> bool {
    line.starts_with("index ")
        || line.starts_with("create file mode ")
        || line.starts_with("new file mode ")
        || line.starts_with("deleted file mode ")
        || line.starts_with("rename from ")
        || line.starts_with("rename to ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn read(records: &[Value]) -> Option<super::super::Session> {
        let mut reader = Reader::default();
        for record in records {
            reader.push(record, Default::default());
        }
        reader.finish()
    }

    fn start() -> Value {
        json!({
            "id": "evt-start",
            "type": "session.start",
            "timestamp": "2026-12-14T10:00:00Z",
            "data": { "sessionId": "session-anonyme", "selectedModel": "model-a" }
        })
    }

    #[test]
    fn shutdown_totals_replace_incremental_usage_and_preserve_explicit_zero() {
        let session = read(&[
            start(),
            json!({"type":"assistant.usage","data":{"inputTokens":12,"outputTokens":0}}),
            json!({"type":"session.shutdown","data":{"modelMetrics":{
                "model-a":{"usage":{"inputTokens":12,"outputTokens":0}},
                "model-b":{"usage":{"inputTokens":7,"outputTokens":0}}
            }}}),
        ])
        .unwrap();
        assert_eq!(session.stats.input.value, Some(19));
        assert_eq!(session.stats.output.value, Some(0));
    }

    #[test]
    fn child_events_compactions_and_repeated_calls_stay_separate() {
        let session = read(&[
            start(),
            json!({"type":"session.compaction_start","data":{}}),
            json!({"type":"session.compaction_complete","data":{"success":true}}),
            json!({"type":"session.model_change","data":{"newModel":"model-b"}}),
            json!({"type":"session.compaction_complete","data":{"success":false}}),
            json!({"type":"session.compaction_start","agentId":"review","data":{}}),
            json!({"type":"assistant.usage","agentId":"review","data":{"inputTokens":32,"model":"model-c"}}),
            json!({"type":"tool.execution_start","agentId":"review","data":{"toolCallId":"one","toolName":"view"}}),
            json!({"type":"tool.execution_start","data":{"toolCallId":"one","toolName":"view"}}),
            json!({"type":"tool.execution_start","data":{"toolCallId":"two","toolName":"view"}}),
        ]).unwrap();
        assert_eq!(session.stats.compactions.len(), 2);
        assert_eq!(
            session.stats.compactions[1].model.as_deref(),
            Some("model-b")
        );
        assert_eq!(session.stats.errors.value, Some(1));
        assert_eq!(session.stats.calls.value, Some(2));
        assert_eq!(session.stats.input.value, None);
        let agent = &session.agents[0];
        assert_eq!(agent.stats.calls.value, Some(1));
        assert_eq!(agent.stats.compactions[0].model, None);
        assert_eq!(agent.stats.compactions[0].status, "Fin inconnue");
        assert_eq!(agent.stats.input.value, Some(32));
    }

    #[test]
    fn requires_explicit_session_start_id() {
        assert!(read(&[]).is_none());
        assert!(read(&[json!({"type":"assistant.message","data":{"model":"m"}})]).is_none());
        assert!(read(&[json!({"type":"session.start","data":{"sessionId":""}})]).is_none());
        assert!(read(&[json!({"type":"session.start","data":{"sessionId":null}})]).is_none());
    }

    #[test]
    fn collects_models_inventory_and_skill_phase() {
        let session = read(&[
            start(),
            json!({"type":"session.model_change","data":{"newModel":"model-b"}}),
            json!({"type":"assistant.message","data":{"model":"model-c"}}),
            json!({"type":"session.tool_baseline","data":{"tools":[{"name":"shell"}]}}),
            json!({"type":"session.skills_loaded","data":{"skills":[{"name":"review"}]}}),
            json!({"type":"skill.invoked","data":{"name":"review","trigger":"context-load"}}),
            json!({"type":"skill.invoked","data":{"name":"debug","trigger":"agent-invoked"}}),
            json!({"type":"skill.invoked","data":{"name":"write","trigger":"user-invoked"}}),
            json!({"type":"skill.invoked","data":{"name":"implicit"}}),
            json!({"type":"session.mcp_servers_loaded","data":{"servers":[{"name":"docs"}]}}),
            json!({"type":"session.mcp_server_tools_loaded","data":{"serverName":"docs","toolCount":3}}),
        ]).unwrap();
        assert!(session.native);
        assert_eq!(session.id, "session-anonyme");
        assert_eq!(session.started_at, "2026-12-14T10:00:00Z");
        assert_eq!(
            session.models,
            ["model-a", "model-b", "model-c"].map(str::to_owned).into()
        );
        assert_eq!(session.tools.available, ["shell"].map(str::to_owned).into());
        assert_eq!(
            session.skills.available,
            ["review"].map(str::to_owned).into()
        );
        assert_eq!(session.skills.loaded, ["review"].map(str::to_owned).into());
        assert_eq!(
            session.skills.invoked,
            ["debug", "implicit", "write"].map(str::to_owned).into()
        );
        assert_eq!(session.mcp.available, ["docs"].map(str::to_owned).into());
        assert_eq!(session.mcp.loaded, ["docs"].map(str::to_owned).into());
    }

    #[test]
    fn activity_tracks_latest_timestamp_without_changing_session_start() {
        let start = json!({
            "type":"session.start",
            "timestamp":"2026-12-14T10:00:00+01:00",
            "data":{"sessionId":"activity-test","selectedModel":"model-a"}
        });
        let session = read(&[
            start,
            json!({"type":"unknown.event","timestamp":"2026-12-14T10:02:00Z"}),
            json!({"type":"assistant.message","timestamp":"2026-12-14T09:30:00Z","data":{"model":"model-b"}}),
        ]).unwrap();
        assert_eq!(session.started_at, "2026-12-14T10:00:00+01:00");
        assert_eq!(session.activity_at(), "2026-12-14T10:02:00.000000000Z");
    }

    #[test]
    fn keeps_only_confirmed_edit_diffs_and_discards_surrounding_output() {
        let patch = "before prompt\ndiff --git a/private/secret.rs b/private/secret.rs\nindex abc..def 100644\n--- a/private/secret.rs\n+++ b/private/secret.rs\n@@ -1 +1 @@\n-old\n+new\n+command output and secret argument";
        let session = read(&[
            start(),
            json!({"type":"tool.execution_start","data":{"toolName":"apply_patch","toolCallId":"call-ok"}}),
            json!({"type":"tool.execution_complete","data":{"toolCallId":"call-ok","success":true,"result":{"detailedContent":patch}}}),
            json!({"type":"tool.execution_start","data":{"toolName":"edit_file","toolCallId":"call-fail"}}),
            json!({"type":"tool.execution_complete","data":{"toolCallId":"call-fail","success":false,"result":{"detailedContent":patch}}}),
            json!({"type":"tool.execution_start","data":{"toolName":"shell","toolCallId":"call-shell"}}),
            json!({"type":"tool.execution_complete","data":{"toolCallId":"call-shell","success":true,"result":{"detailedContent":patch}}}),
        ]).unwrap();
        assert_eq!(session.changes.len(), 1);
        assert_eq!(session.changes[0].label, "apply_patch");
        let diff = session.changes[0].diff.as_deref().unwrap();
        assert!(diff.starts_with("diff --git"));
        assert!(diff.contains("@@ -1 +1 @@"));
        assert!(diff.contains("--- a/private/secret.rs"));
        assert!(!diff.contains("before prompt"));
        assert!(!diff.contains("+command output"));
        assert!(!diff.contains("secret argument"));
    }

    #[test]
    fn reads_copilot_creations_deletions_and_blank_context_without_repeating_events() {
        let patch = concat!(
            "diff --git a/new b/new\ncreate file mode 100644\nindex 000..abc\n",
            "--- /dev/null\n+++ b/new\ncopilot:extra-v1\n@@ -1,0 +1,1 @@\n+added\n\n",
            "diff --git a/old b/old\nindex def..000\n",
            "--- a/old\n+++ /dev/null\ncopilot:extra-v1\n@@ -1 +0,0 @@\n-removed\n",
            "--- a/existing\n+++ b/existing\n@@ -1,2 +1,2 @@\n-old\n+new\n \n"
        );
        let event = json!({"id":"done","type":"tool.execution_complete","data":{
            "fileEdits":[{"path":"new"},{"path":"old"},{"path":"existing"}],
            "success":true,"result":{"detailedContent":patch}
        }});
        let session = read(&[start(), event.clone(), event]).unwrap();
        assert_eq!(session.changes.len(), 1);
        assert!(!session.changes[0].partial);
        let diff = session.changes[0].diff.as_deref().unwrap();
        assert_eq!(diff.matches("@@ -").count(), 3);
        assert!(diff.contains("create file mode 100644"));
        assert!(!diff.contains("copilot:"));
        assert!(diff.ends_with("\n \n"));
    }

    #[test]
    fn missing_hunks_are_not_reconstructed_from_file_edits() {
        let patch =
            "--- a/x\n+++ b/x\n@@ -1 +1 @@\n-one\n+two\n--- a/y\n+++ b/y\n@@ -1 +1 @@\n-incomplete";
        let event = json!({"type":"tool.execution_complete","data":{
            "fileEdits":[{"path":"x"},{"path":"y"}],"result":{"detailedContent":patch}
        }});
        let session = read(&[start(), event]).unwrap();
        assert!(session.changes[0].partial);
        let diff = session.changes[0].diff.as_deref().unwrap();
        assert!(diff.contains("+two"));
        assert!(!diff.contains("incomplete"));
    }

    #[test]
    fn rejects_journals_with_conflicting_session_ids() {
        let other = json!({"type":"session.start","data":{"sessionId":"unrelated"}});
        assert!(read(&[start(), other]).is_none());
    }

    #[test]
    fn file_edits_are_labeled_by_basename_and_diff_is_optional() {
        let session = read(&[
            start(),
            json!({"type":"tool.execution_start","data":{"toolName":"apply_patch","toolCallId":"call-1"}}),
            json!({"type":"tool.execution_complete","data":{"toolCallId":"call-1","success":true,"fileEdits":[{"kind":"created","path":"C:\\private\\one.rs"},{"kind":"edited","path":"/secret/two.rs"}],"result":{"detailedContent":"not a diff"}}}),
        ]).unwrap();
        assert_eq!(session.changes.len(), 1);
        assert_eq!(session.changes[0].label, "one.rs, two.rs");
        assert!(session.changes[0].diff.is_none());
    }

    #[test]
    fn deduplicates_event_ids_and_records_tool_and_mcp_invocations() {
        let call = json!({
            "id":"tool-start", "type":"tool.execution_start",
            "data":{"toolName":"mcp","toolCallId":"c1","mcpConfigServerName":"docs","mcpToolName":"search"}
        });
        let session = read(&[
            start(), call.clone(), call,
            json!({"id":"done","type":"tool.execution_complete","data":{"toolCallId":"c1","success":true,"fileEdits":[]}}),
        ]).unwrap();
        assert_eq!(session.tools.invoked, ["mcp"].map(str::to_owned).into());
        assert_eq!(
            session.mcp.invoked,
            ["docs/search"].map(str::to_owned).into()
        );
        assert!(session.changes.is_empty());
    }
}
