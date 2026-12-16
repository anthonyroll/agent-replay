use super::{Edge, Sample, Track};
use crate::imports::{codex::status_failed, index::Kind};
use serde_json::Value;

#[derive(Default)]
pub(super) struct Decoder {
    pending_step: Option<(u64, &'static str, String)>,
}

fn text(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| !s.is_empty())
}

fn tool(name: Option<&str>, edge: Edge, id: Option<&str>) -> Sample {
    let name = name.unwrap_or("Outil");
    let track = if name.starts_with("mcp__") {
        Track::Mcp
    } else {
        Track::Tool
    };
    Sample::new(track, name).edge(edge, id)
}

fn ordinary() -> Sample {
    Sample::new(Track::Other, "Événement")
}

impl Decoder {
    pub(super) fn decode(&mut self, kind: Kind, event: &Value) -> Vec<Sample> {
        match kind {
            Kind::Codex => codex(event),
            Kind::Claude => claude(event),
            Kind::Antigravity => antigravity(event, &mut self.pending_step),
            _ => vec![ordinary()],
        }
    }
}

fn codex(event: &Value) -> Vec<Sample> {
    let data = &event["payload"];
    let kind = text(&event["type"]).unwrap_or_default();
    let subtype = text(&data["type"]).unwrap_or_default();
    let id = text(&data["call_id"]).or_else(|| text(&data["id"]));
    let turn = text(&data["turn_id"]).or_else(|| text(&event["turn_id"]));
    let name = text(&data["name"]);
    let sample = match (kind, subtype) {
        ("event_msg", "task_started" | "turn_started") | ("turn.started", _) => {
            Sample::new(Track::Turn, "Début du tour").edge(Edge::TurnStart, turn.or(id))
        }
        ("event_msg", "task_complete" | "turn_complete" | "turn_completed")
        | ("turn.completed", _) => {
            Sample::new(Track::Turn, "Fin du tour").edge(Edge::TurnEnd, turn)
        }
        ("turn_context", _) => Sample::new(Track::Turn, "Contexte du tour"),
        ("response_item", "message") => Sample::new(Track::Other, "Message"),
        ("response_item", "function_call" | "custom_tool_call") => {
            if let Some(server) = text(&data["namespace"]).and_then(|ns| ns.strip_prefix("mcp__")) {
                Sample::new(
                    Track::Mcp,
                    format!("MCP · {server}/{}", name.unwrap_or("Outil")),
                )
                .edge(Edge::ToolStart, id)
            } else {
                tool(name, Edge::ToolStart, id)
            }
        }
        ("response_item", "function_call_output" | "custom_tool_call_output") => {
            tool(None, Edge::ToolEnd, id)
        }
        ("event_msg", "mcp_tool_call_begin" | "mcp_tool_call_end") => {
            let invocation = &data["invocation"];
            let edge = if subtype == "mcp_tool_call_begin" {
                Edge::ToolStart
            } else {
                Edge::ToolEnd
            };
            let sample = if edge == Edge::ToolEnd && status_failed(data) == Some(true) {
                Sample::new(Track::Error, "Échec MCP")
            } else {
                Sample::new(Track::Mcp, text(&invocation["tool"]).unwrap_or("MCP"))
            };
            sample.edge(edge, id.or_else(|| text(&invocation["call_id"])))
        }
        ("event_msg", "exec_command_end" | "patch_apply_end") => {
            if status_failed(data) == Some(true) {
                Sample::new(Track::Error, "Échec de l’outil").edge(Edge::ToolEnd, id)
            } else {
                tool(None, Edge::ToolEnd, id)
            }
        }
        ("turn.failed" | "error", _) | ("event_msg", "turn_failed" | "error") => {
            Sample::new(Track::Error, "Erreur")
        }
        ("event_msg", "skill_invoked") => Sample::new(Track::Skill, name.unwrap_or("Compétence")),
        ("compacted", _)
        | ("event_msg", "context_compacted")
        | ("response_item", "context_compaction") => Sample::new(Track::Compaction, "Compactage"),
        ("event_msg", "token_count") => match data["info"]["context_tokens"].as_u64() {
            Some(tokens) => {
                Sample::new(Track::Context, format!("Contexte · {tokens} tokens")).context(
                    super::context::Reading::new(tokens, &data["info"]["model_context_window"]),
                )
            }
            None => Sample::new(Track::Other, "Consommation du tour"),
        },
        ("event_msg", "approval_requested" | "permission_requested") => {
            Sample::new(Track::Other, "Attente de validation").edge(Edge::WaitStart, id)
        }
        ("event_msg", "approval_resolved" | "permission_resolved") => {
            Sample::new(Track::Other, "Fin de validation").edge(Edge::WaitEnd, id)
        }
        ("item.started" | "item.completed", _)
        | ("event_msg", "item_started" | "item_completed") => {
            let item = event.get("item").unwrap_or(&data["item"]);
            let item_id = text(&item["call_id"]).or_else(|| text(&item["id"]));
            let started = kind == "item.started" || subtype == "item_started";
            let edge = if started {
                Edge::ToolStart
            } else {
                Edge::ToolEnd
            };
            match text(&item["type"]) {
                Some(_) if !started && status_failed(item) == Some(true) => {
                    Sample::new(Track::Error, "Échec de l’outil").edge(edge, item_id)
                }
                Some("McpToolCall" | "mcp_tool_call") => {
                    Sample::new(Track::Mcp, "MCP").edge(edge, item_id)
                }
                Some(
                    "CommandExecution" | "command_execution" | "FileChange" | "file_change"
                    | "WebSearch" | "web_search" | "ImageView" | "image_view",
                ) => tool(None, edge, item_id),
                Some("ContextCompaction" | "context_compaction") => {
                    Sample::new(Track::Compaction, "Compactage")
                }
                _ => ordinary(),
            }
        }
        _ => ordinary(),
    };
    vec![sample]
}

fn claude(event: &Value) -> Vec<Sample> {
    let kind = text(&event["type"]).unwrap_or_default();
    if kind == "system" && event["subtype"] == "compact_boundary" {
        return vec![Sample::new(Track::Compaction, "Compactage")];
    }
    let message = &event["message"];
    let mut samples = Vec::new();
    if kind == "assistant" {
        samples.push(Sample::new(Track::Turn, "Réponse"));
    }
    if let Some(blocks) = message["content"].as_array() {
        for block in blocks {
            match (kind, text(&block["type"])) {
                ("assistant", Some("tool_use")) => {
                    let name = text(&block["name"]);
                    let id = text(&block["id"]);
                    if name == Some("Skill") {
                        samples.push(
                            Sample::new(
                                Track::Skill,
                                text(&block["input"]["skill"]).unwrap_or("Skill"),
                            )
                            .edge(Edge::ToolStart, id),
                        );
                    } else {
                        samples.push(tool(name, Edge::ToolStart, id));
                    }
                }
                ("user", Some("tool_result")) => {
                    let id = text(&block["tool_use_id"]);
                    samples.push(if block["is_error"] == true {
                        Sample::new(Track::Error, "Échec de l’outil").edge(Edge::ToolEnd, id)
                    } else {
                        tool(None, Edge::ToolEnd, id)
                    });
                }
                _ => {}
            }
        }
    }
    if samples.is_empty() {
        samples.push(ordinary());
    }
    samples
}

fn antigravity(event: &Value, pending: &mut Option<(u64, &'static str, String)>) -> Vec<Sample> {
    let previous = pending.take();
    match text(&event["type"]) {
        Some("PLANNER_RESPONSE") => {
            let mut samples = vec![Sample::new(Track::Turn, "Réponse")];
            if let Some(calls) = event["tool_calls"].as_array() {
                for (i, call) in calls.iter().enumerate() {
                    let id = event["step_index"]
                        .as_u64()
                        .map(|step| format!("{step}-{i}"));
                    if calls.len() == 1
                        && let Some(step) =
                            event["step_index"].as_u64().and_then(|n| n.checked_add(1))
                        && let Some(name) = text(&call["name"])
                    {
                        let action = if name == "run_command" {
                            Some("RUN_COMMAND")
                        } else if crate::imports::antigravity::is_editor(name)
                            && call["args"]["TargetFile"].is_string()
                        {
                            Some("CODE_ACTION")
                        } else {
                            None
                        };
                        *pending = action.map(|a| (step, a, format!("{}-0", step - 1)));
                    }
                    samples.push(tool(text(&call["name"]), Edge::ToolStart, id.as_deref()));
                }
            }
            samples
        }
        Some("CODE_ACTION" | "RUN_COMMAND") if event["source"] == "MODEL" => {
            let id = previous
                .filter(|(step, action, _)| {
                    event["step_index"] == *step && event["type"] == *action
                })
                .map(|(_, _, id)| id);
            if event["status"] == "ERROR" || !event["error"].is_null() {
                vec![
                    Sample::new(Track::Error, "Échec de l’outil")
                        .edge(Edge::ToolEnd, id.as_deref()),
                ]
            } else if event["status"] == "DONE" {
                vec![tool(None, Edge::ToolEnd, id.as_deref())]
            } else {
                vec![ordinary()]
            }
        }
        _ => vec![ordinary()],
    }
}
