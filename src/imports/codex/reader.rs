use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use super::{Origin, Session, changes};
use crate::imports::{RootSource, edition::Record};

#[derive(Default)]
pub(super) struct Reader {
    session: Option<Session>,
    pub ignored: bool,
    conflicting_ids: bool,
    completed: BTreeSet<String>,
    proposed: BTreeMap<String, super::super::Change>,
    compaction_markers: BTreeSet<String>,
    last_compaction: Option<(String, String)>,
    explicit_turn: bool,
}

fn text(value: &Value) -> Option<&str> {
    value
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.contains(char::is_control))
}

fn origin(meta: &Value) -> Origin {
    let source = &meta["source"];
    let client = text(&meta["originator"])
        .unwrap_or_default()
        .to_ascii_lowercase();
    if source.get("subagent").is_some() || meta["thread_source"] == "subagent" {
        Origin::Agent
    } else if matches!(source.as_str(), Some("cli" | "exec")) {
        Origin::Cli
    } else if matches!(
        client.as_str(),
        "codex desktop" | "codex_desktop" | "codex-desktop"
    ) || source == "desktop"
    {
        Origin::Desktop
    } else if matches!(
        client.as_str(),
        "codex_cli_rs" | "codex_cli" | "codex_exec" | "codex-cli"
    ) {
        Origin::Cli
    } else {
        Origin::Codex
    }
}

impl Reader {
    pub fn push(&mut self, record: &Value, at: Record) -> bool {
        let kind = record["type"].as_str().unwrap_or_default();
        let data = &record["payload"];
        if matches!(kind, "session_meta" | "thread.started") {
            let stream = kind == "thread.started";
            if data["thread_source"] == "guardian_review"
                || data["source"]["subagent"]["other"] == "guardian"
                || data["source"].get("internal").is_some()
            {
                self.ignored = true;
                return false;
            }
            let Some(id) = text(if stream {
                &record["thread_id"]
            } else {
                &data["id"]
            }) else {
                return true;
            };
            if let Some(session) = &mut self.session {
                self.conflicting_ids |= session.id != id;
                session.record_root(if stream { record } else { data }, RootSource::Cwd);
                for stamp in [text(&record["timestamp"]), text(&data["timestamp"])]
                    .into_iter()
                    .flatten()
                {
                    session.record_activity(stamp);
                }
                return !self.conflicting_ids;
            }
            let started_at = text(&data["timestamp"])
                .or_else(|| text(&record["timestamp"]))
                .unwrap_or_default();
            let mut session = Session {
                id: id.into(),
                title: if stream {
                    Session::explicit_title(&record["title"])
                } else {
                    Session::explicit_title(&data["thread_name"])
                        .or_else(|| Session::explicit_title(&data["title"]))
                },
                started_at: started_at.into(),
                origin: if stream { Origin::Cli } else { origin(data) },
                native: true,
                ..Session::default()
            };
            session.record_root(if stream { record } else { data }, RootSource::Cwd);
            session.record_activity(started_at);
            session.stats.record(text(&data["model"]));
            if let Some(model) = text(&data["model"]).or_else(|| text(&record["model"])) {
                session.models.insert(model.into());
            }
            if let Some(stamp) = text(&record["timestamp"]) {
                session.record_activity(stamp);
            }
            if session.origin == Origin::Agent {
                let spawn = &data["source"]["subagent"]["thread_spawn"];
                session.parent_id = text(&data["parent_thread_id"])
                    .or_else(|| text(&spawn["parent_thread_id"]))
                    .or_else(|| text(&data["session_id"]))
                    .filter(|s| *s != id)
                    .map(str::to_owned);
                session.agent_name = text(&data["agent_nickname"])
                    .or_else(|| text(&spawn["agent_nickname"]))
                    .or_else(|| text(&data["agent_path"]).and_then(|s| s.rsplit('/').next()))
                    .map(str::to_owned);
            }
            for tool in data["dynamic_tools"].as_array().into_iter().flatten() {
                if let Some(name) = text(&tool["name"]) {
                    session.tools.available.insert(name.into());
                }
            }
            self.session = Some(session);
            return true;
        }

        if self.session.is_none() {
            return true;
        }
        let event = data["type"].as_str().unwrap_or_default();
        self.metrics(kind, event, record, data);
        let session = self.session.as_mut().unwrap();
        let stamp = text(&record["timestamp"]).or_else(|| text(&data["timestamp"]));
        for timestamp in [text(&record["timestamp"]), text(&data["timestamp"])]
            .into_iter()
            .flatten()
        {
            session.record_activity(timestamp);
        }
        match (kind, event) {
            ("event_msg", "thread_name_updated")
                if text(&data["thread_id"]) == Some(&session.id) =>
            {
                if let Some(title) = Session::explicit_title(&data["thread_name"]) {
                    session.title = Some(title);
                }
            }
            ("response_item", "function_call" | "custom_tool_call") => {
                if let Some(name) = text(&data["name"]) {
                    tool(session, name, text(&data["namespace"]));
                    if name == "apply_patch"
                        && data["namespace"].is_null()
                        && let Some(id) = text(&data["call_id"])
                        && let Some(change) = changes::proposal(data)
                    {
                        // Le texte se trouve dans la proposition, pas dans sa confirmation.
                        self.proposed.insert(id.into(), change.at(at));
                    }
                }
            }
            ("response_item", "custom_tool_call_output" | "function_call_output") => {
                session
                    .stats
                    .costs
                    .output(text(&data["call_id"]), data, data["output"].as_str());
                if let Some(id) = text(&data["call_id"])
                    && let Some(change) = self.proposed.remove(id)
                    && changes::confirmed(&data["output"])
                    && self.completed.insert(id.into())
                {
                    session.confirm_change(change, Some(id), Some("apply_patch"), stamp);
                }
            }
            ("event_msg", "mcp_tool_call_begin" | "mcp_tool_call_end") => {
                mcp(session, &data["invocation"])
            }
            ("event_msg", "exec_command_end") => {
                session.tools.invoked.insert("exec_command".into());
            }
            ("event_msg", "patch_apply_end") => self.patch(data, stamp, at),
            ("event_msg", "item_completed") => self.item(&data["item"], stamp, at),
            ("item.completed", _) => self.item(&record["item"], stamp, at),
            _ => {}
        }
        true
    }

    fn metrics(&mut self, kind: &str, event: &str, record: &Value, data: &Value) {
        let session = self.session.as_mut().unwrap();
        let stats = &mut session.stats;
        let stamp = text(&record["timestamp"]).or_else(|| text(&data["timestamp"]));
        let model = text(&data["model"]).or_else(|| text(&record["model"]));
        if let Some(model) = model {
            session.models.insert(model.into());
        }
        stats.record(model);
        let id = text(&data["call_id"]).or_else(|| text(&data["id"]));
        let turn = text(&data["turn_id"]).or_else(|| text(&record["turn_id"]));
        let marker = match (kind, event) {
            ("event_msg", "task_started" | "turn_started") | ("turn.started", _) => {
                self.explicit_turn = true;
                stats.begin_turn(turn.or(id), stamp);
                return;
            }
            ("turn_context", _) if !self.explicit_turn => {
                stats.begin_turn(turn, stamp);
                return;
            }
            ("turn.completed", _) => {
                let usage = record.get("usage").unwrap_or(&data["usage"]);
                stats.cache_usage(
                    usage["input_tokens"].as_u64(),
                    usage["cached_input_tokens"].as_u64(),
                    false,
                );
                stats.usage(
                    usage["input_tokens"].as_u64(),
                    usage["output_tokens"].as_u64(),
                );
                stats.costs.billing(usage["billed_tokens"].as_u64());
                stats.end_turn(turn, stamp);
                return;
            }
            ("event_msg", "task_complete" | "turn_complete" | "turn_completed") => {
                stats.end_turn(turn, stamp);
                return;
            }
            ("turn.failed" | "error", _) | ("event_msg", "turn_failed" | "error") => {
                stats.error();
                return;
            }
            ("event_msg", "token_count") => {
                if let Some(tokens) = data["info"]["context_tokens"].as_u64() {
                    stats.timeline.context_tokens = Some(tokens);
                }
                let total = &data["info"]["total_token_usage"];
                if total.is_object() {
                    stats.cache_usage(
                        total["input_tokens"].as_u64(),
                        total["cached_input_tokens"].as_u64(),
                        true,
                    );
                    stats.timeline.cumulative(
                        total["input_tokens"].as_u64(),
                        total["output_tokens"].as_u64(),
                    );
                    if let Some(billed) = total["billed_tokens"].as_u64() {
                        stats.costs.billed.value = Some(billed);
                        stats.costs.billed.partial = false;
                    } else {
                        stats.costs.billed.partial = true;
                    }
                    stats.total_usage(
                        total["input_tokens"].as_u64(),
                        total["output_tokens"].as_u64(),
                    );
                } else if let Some(last) = data["info"].get("last_token_usage") {
                    // Un dernier relevé isolé ne constitue pas un total de session.
                    if stats.input.value.is_none() || stats.input.partial {
                        stats.input.value = last["input_tokens"].as_u64();
                        stats.input.partial = true;
                    }
                    if stats.output.value.is_none() || stats.output.partial {
                        stats.output.value = last["output_tokens"].as_u64();
                        stats.output.partial = true;
                    }
                }
                return;
            }
            ("response_item", "function_call" | "custom_tool_call") => {
                let name = text(&data["name"]);
                let qualified = text(&data["namespace"])
                    .zip(name)
                    .map(|(ns, n)| format!("{ns}.{n}"));
                stats.tool(id, qualified.as_deref().or(name), stamp, true, None);
                return;
            }
            ("event_msg", "skill_invoked") => {
                if let Some(name) = text(&data["name"]) {
                    session.skills.invoked.insert(name.into());
                    stats.timeline.skill(name);
                }
                stats
                    .costs
                    .skills
                    .record(data["token_count"].as_u64(), None);
                return;
            }
            (
                "event_msg",
                "exec_command_end"
                | "patch_apply_end"
                | "mcp_tool_call_begin"
                | "mcp_tool_call_end",
            ) => {
                let key = id.or_else(|| text(&data["invocation"]["call_id"]));
                let name = match event {
                    "exec_command_end" => Some("exec_command"),
                    "patch_apply_end" => Some("apply_patch"),
                    _ => text(&data["invocation"]["tool"]),
                };
                stats.tool(
                    key,
                    name,
                    stamp,
                    event == "mcp_tool_call_begin",
                    status_failed(data),
                );
                if event == "exec_command_end" {
                    stats
                        .costs
                        .output(key, data, data["aggregated_output"].as_str());
                }
                return;
            }
            ("event_msg", "item_started" | "item_completed")
            | ("item.started" | "item.completed", _) => {
                let item = record.get("item").unwrap_or(&data["item"]);
                let key = text(&item["call_id"]).or_else(|| text(&item["id"]));
                let completed = kind == "item.completed" || event == "item_completed";
                match item["type"].as_str() {
                    Some(
                        "CommandExecution" | "command_execution" | "McpToolCall" | "mcp_tool_call"
                        | "WebSearch" | "web_search" | "ImageView" | "image_view" | "FileChange"
                        | "file_change",
                    ) => {
                        if completed || key.is_some() {
                            let name = match item["type"].as_str() {
                                Some("CommandExecution" | "command_execution") => {
                                    Some("exec_command")
                                }
                                Some("FileChange" | "file_change") => Some("apply_patch"),
                                Some("WebSearch" | "web_search") => Some("web_search"),
                                Some("ImageView" | "image_view") => Some("view_image"),
                                _ => text(&item["tool"]),
                            };
                            stats.tool(key, name, stamp, !completed, status_failed(item));
                            if completed {
                                stats
                                    .costs
                                    .output(key, item, item["aggregated_output"].as_str());
                            }
                        }
                        return;
                    }
                    Some("ContextCompaction" | "context_compaction") if completed => key,
                    _ => return,
                }
            }
            ("compacted", _)
            | ("event_msg", "context_compacted")
            | ("response_item", "context_compaction") => text(&data["item_id"]).or(id),
            _ => return,
        };
        if marker.is_some_and(|id| !self.compaction_markers.insert(id.into())) {
            return;
        }
        // Un même compactage peut être écrit comme résultat et comme notification.
        let variant = if kind == "event_msg" { event } else { kind };
        if let Some(at) = stamp
            && let Some((last_at, last_kind)) = &self.last_compaction
            && at == last_at
            && variant != last_kind
            && marker.is_none()
        {
            return;
        }
        self.last_compaction = stamp.map(|at| (at.into(), variant.into()));
        stats.compact(stamp);
        let fields = record
            .get("item")
            .or_else(|| data.get("item"))
            .unwrap_or(data);
        let marker = stats.compactions.last_mut().unwrap();
        marker.read_volumes(fields);
        if status_failed(fields) == Some(true) {
            marker.status = "Échec".into();
        } else {
            stats.timeline.context_tokens = marker.after;
        }
        let usage = &fields["compaction_tokens_used"];
        stats.costs.compact.record(
            super::super::costs::token_sum(usage["input"].as_u64(), usage["output"].as_u64()),
            None,
        );
    }

    fn item(&mut self, item: &Value, stamp: Option<&str>, at: Record) {
        let session = self.session.as_mut().unwrap();
        match item["type"].as_str() {
            Some("FileChange" | "file_change") => self.patch(item, stamp, at),
            Some("McpToolCall" | "mcp_tool_call") => mcp(session, item),
            Some("CommandExecution" | "command_execution") => {
                session.tools.invoked.insert("exec_command".into());
            }
            Some("WebSearch" | "web_search") => {
                session.tools.invoked.insert("web_search".into());
            }
            Some("ImageView" | "image_view") => {
                session.tools.invoked.insert("view_image".into());
            }
            _ => {}
        }
    }

    fn patch(&mut self, item: &Value, stamp: Option<&str>, at: Record) {
        let session = self.session.as_mut().unwrap();
        session.tools.invoked.insert("apply_patch".into());
        let id = text(&item["call_id"]).or_else(|| text(&item["id"]));
        if let Some(id) = id {
            self.proposed.remove(id);
        }
        if item["success"] == false
            || !(item["status"] == "completed"
                || (item["status"].is_null() && item["success"] == true))
        {
            return;
        }
        if let Some(change) = changes::file_change(&item["changes"])
            && id.is_none_or(|id| self.completed.insert(id.into()))
        {
            session.confirm_change(change.at(at), id, Some("apply_patch"), stamp);
        }
    }

    pub fn finish(self) -> Option<Session> {
        self.session
            .filter(|_| !self.conflicting_ids && !self.ignored)
    }
}

pub(in crate::imports) fn status_failed(value: &Value) -> Option<bool> {
    if let Some(code) = value["exit_code"].as_i64() {
        return Some(code != 0);
    }
    if let Some(success) = value["success"].as_bool() {
        return Some(!success);
    }
    match value["status"].as_str()? {
        "failed" | "error" => Some(true),
        "completed" | "success" => Some(false),
        _ => None,
    }
}

fn mcp(session: &mut Session, item: &Value) {
    if let (Some(server), Some(name)) = (text(&item["server"]), text(&item["tool"])) {
        session.mcp.invoked.insert(format!("{server}/{name}"));
    }
}

fn tool(session: &mut Session, name: &str, namespace: Option<&str>) {
    if let Some(server) = namespace.and_then(|s| s.strip_prefix("mcp__")) {
        session.mcp.invoked.insert(format!("{server}/{name}"));
    } else if let Some((server, tool)) = name.strip_prefix("mcp__").and_then(|s| s.split_once("__"))
    {
        session.mcp.invoked.insert(format!("{server}/{tool}"));
    } else {
        session
            .tools
            .invoked
            .insert(namespace.map_or_else(|| name.into(), |ns| format!("{ns}.{name}")));
    }
}
