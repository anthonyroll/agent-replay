use super::{Edge, Sample, Track, optimization::Signal};
use crate::imports::index::Kind;
use serde_json::Value;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ActionKind {
    Read,
    Search,
    Edit,
    EditRequest,
    Command,
    Mcp,
    Skill,
    Agent,
    Other,
}

#[derive(Debug)]
pub(crate) enum FactKind {
    User(String),
    MissingRequest,
    Assistant {
        text: String,
        final_attested: bool,
        can_end_turn: bool,
    },
    Action {
        nature: ActionKind,
        name: String,
        target: Option<String>,
    },
    Result {
        success: Option<bool>,
        blocked: bool,
        error: Option<String>,
    },
    TurnStart,
    TurnEnd,
    ModelChange,
    Compaction,
    Error {
        error: Option<String>,
    },
    Technical,
}

#[derive(Debug)]
pub(crate) struct Fact {
    pub(super) signals: Vec<Signal>,
    // Plusieurs appels d’outil peuvent partager une ligne du journal.
    pub ordinal: usize,
    pub kind: FactKind,
    pub turn: Option<String>,
    pub operation: Option<String>,
    pub technical_type: Option<String>,
    pub technical_id: Option<String>,
    pub model: Option<String>,
}

#[derive(Default)]
pub(crate) struct Story {
    pub(super) collect_signals: bool,
    turn: Option<String>,
    pending: HashMap<String, Option<String>>,
}

fn text(value: &Value) -> Option<&str> {
    value.as_str().filter(|s| !s.is_empty())
}

fn first<'a>(values: impl IntoIterator<Item = &'a Value>) -> Option<&'a str> {
    values.into_iter().find_map(text)
}

fn message(value: &Value) -> Option<String> {
    if let Some(s) = text(value) {
        return Some(s.to_owned());
    }
    let blocks = value.as_array()?;
    let parts: Vec<_> = blocks
        .iter()
        .filter_map(|block| match text(&block["type"]) {
            Some("text" | "input_text" | "output_text") => text(&block["text"]),
            _ => None,
        })
        .collect();
    (!parts.is_empty()).then(|| parts.join("\n"))
}

fn action_kind(name: &str, track: Track) -> ActionKind {
    let lower = name.to_ascii_lowercase();
    if track == Track::Mcp || lower.starts_with("mcp__") {
        ActionKind::Mcp
    } else if track == Track::Skill || lower == "skill" {
        ActionKind::Skill
    } else if track == Track::Agent || matches!(lower.as_str(), "task" | "spawn_agent" | "delegate")
    {
        ActionKind::Agent
    } else if matches!(
        lower.as_str(),
        "view" | "read" | "read_file" | "read_file_content" | "view_file"
    ) {
        ActionKind::Read
    } else if matches!(
        lower.as_str(),
        "grep" | "glob" | "search" | "search_files" | "grep_search" | "find_by_name" | "web_search"
    ) {
        ActionKind::Search
    } else if matches!(
        lower.as_str(),
        "edit"
            | "write"
            | "create"
            | "multiedit"
            | "multi_edit"
            | "edit_file"
            | "write_file"
            | "write_to_file"
            | "replace_file_content"
            | "multi_replace_file_content"
            | "apply_patch"
    ) {
        ActionKind::EditRequest
    } else if matches!(
        lower.as_str(),
        "bash" | "shell" | "exec_command" | "run_command" | "terminal" | "powershell"
    ) {
        ActionKind::Command
    } else {
        ActionKind::Other
    }
}

fn arguments(value: &Value) -> Option<Value> {
    match value {
        Value::String(s) => serde_json::from_str(s).ok(),
        Value::Object(_) => Some(value.clone()),
        _ => None,
    }
}

fn nonempty(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::String(s) => !s.is_empty(),
        Value::Array(values) => values.iter().any(nonempty),
        Value::Object(values) => values.values().any(nonempty),
        _ => true,
    }
}

fn target(args: &Value, nature: ActionKind) -> Option<String> {
    if nature == ActionKind::Command {
        for field in [&args["command"], &args["cmd"]] {
            if let Some(command) = text(field) {
                return Some(command.to_owned());
            }
            if let Some(parts) = field.as_array()
                && !parts.is_empty()
                && let Some(words) = parts.iter().map(Value::as_str).collect::<Option<Vec<_>>>()
            {
                return Some(words.join(" "));
            }
        }
    }
    [
        "path",
        "file_path",
        "filePath",
        "TargetFile",
        "target_file",
        "command",
        "cmd",
        "query",
        "pattern",
        "skill",
    ]
    .into_iter()
    .find_map(|key| text(&args[key]))
    .map(str::to_owned)
}

fn error_text(value: &Value) -> Option<String> {
    first([&value["message"], &value["code"]])
        .or_else(|| text(value))
        .map(str::to_owned)
}

fn tool_action(
    source: &Value,
    data: &Value,
    item: Option<&Value>,
    track: Track,
) -> (FactKind, Option<String>) {
    let name = first([
        &source["name"],
        &source["tool"],
        &source["toolName"],
        &data["name"],
        &data["toolName"],
    ])
    .or_else(|| {
        item.and_then(|item| match text(&item["type"])? {
            "CommandExecution" | "command_execution" => Some("exec_command"),
            "FileChange" | "file_change" => Some("edit"),
            "WebSearch" | "web_search" => Some("web_search"),
            "ImageView" | "image_view" => Some("view"),
            _ => None,
        })
    })
    .unwrap_or("Outil")
    .to_owned();
    let args = [
        &source["input"],
        &source["args"],
        &source["arguments"],
        &data["arguments"],
    ]
    .into_iter()
    .find_map(arguments);
    let nature = action_kind(&name, track);
    let target = args
        .as_ref()
        .and_then(|args| target(args, nature))
        .or_else(|| item.and_then(|item| target(item, nature)));
    let operation = args.filter(nonempty).and_then(|args| {
        // L'identité de l'opération ne sert qu'au rapprochement en mémoire.
        let server = first([
            &source["namespace"],
            &source["server"],
            &data["namespace"],
            &data["mcpConfigServerName"],
            &data["mcpServerName"],
        ])
        .unwrap_or_default();
        let tool = text(&data["mcpToolName"]).unwrap_or(&name);
        let key = format!("{server:?}:{tool:?}:{args}");
        (key.len() <= 4096 && name != "Outil").then_some(key)
    });
    (
        FactKind::Action {
            nature,
            name,
            target,
        },
        operation,
    )
}

fn tool_result(source: &Value, track: Track) -> FactKind {
    let success = crate::imports::codex::status_failed(source)
        .map(|b| !b)
        .or_else(|| source["is_error"].as_bool().map(|b| !b))
        .or_else(|| match text(&source["status"]) {
            Some("ERROR") => Some(false),
            Some("DONE") => Some(true),
            _ => None,
        })
        .or_else(|| (track == Track::Error).then_some(false));
    let error = error_text(&source["error"]).or_else(|| {
        if success != Some(false) {
            return None;
        }
        first([&source["stderr"], &source["message"]])
            .map(str::to_owned)
            .or_else(|| message(&source["content"]))
    });

    FactKind::Result {
        success,
        blocked: false,
        error,
    }
}

fn message_or_skill(
    kind: Kind,
    event: &Value,
    data: &Value,
    track: Track,
    ordinal: usize,
) -> FactKind {
    if ordinal != 0 {
        return FactKind::Technical;
    }
    let event_type = text(&event["type"]);
    let subtype = text(&data["type"]);
    let content = match kind {
        Kind::Copilot => message(&data["content"]),
        Kind::Codex if event_type == Some("response_item") && subtype == Some("message") => {
            message(&data["content"])
        }
        Kind::Codex
            if event_type == Some("event_msg")
                && matches!(subtype, Some("user_message" | "agent_message")) =>
        {
            message(&data["message"])
        }
        Kind::Claude => message(&data["content"]),
        Kind::Antigravity => message(&event["text"]).or_else(|| message(&event["content"])),
        _ => None,
    };
    let role = match kind {
        Kind::Copilot if event_type == Some("user.message") => Some("user"),
        Kind::Copilot if event_type == Some("assistant.message") => Some("assistant"),
        Kind::Codex if subtype == Some("user_message") => Some("user"),
        Kind::Codex if subtype == Some("agent_message") => Some("assistant"),
        Kind::Codex if subtype == Some("message") => text(&data["role"]),
        Kind::Claude => event_type,
        Kind::Antigravity if event_type == Some("USER_INPUT") => Some("user"),
        Kind::Antigravity if event_type == Some("PLANNER_RESPONSE") => Some("assistant"),
        _ => None,
    };
    match (role, content) {
        (Some("user"), Some(s)) => FactKind::User(s),
        (Some("user"), None) => FactKind::MissingRequest,
        (Some("assistant"), Some(s)) => FactKind::Assistant {
            text: s,
            can_end_turn: kind == Kind::Copilot
                && data["phase"].is_null()
                && data["isFinal"] != false
                && data["toolRequests"].as_array().is_none_or(Vec::is_empty),
            final_attested: data["phase"] == "final_answer"
                || data["stop_reason"] == "end_turn"
                || data["isFinal"] == true,
        },
        _ if track == Track::Skill => FactKind::Action {
            nature: ActionKind::Skill,
            name: first([&data["name"], &data["skill"]])
                .unwrap_or("Skill")
                .to_owned(),
            target: None,
        },
        _ => FactKind::Technical,
    }
}

impl Story {
    pub(super) fn observe(
        &mut self,
        kind: Kind,
        event: &Value,
        sample: &Sample,
        ordinal: usize,
        model_changed: bool,
    ) -> Option<Box<Fact>> {
        let event_type = text(&event["type"]);
        let data = match kind {
            Kind::Copilot => &event["data"],
            Kind::Codex => &event["payload"],
            Kind::Claude => &event["message"],
            _ => event,
        };
        let subtype = text(&data["type"]);
        let item = event
            .get("item")
            .or_else(|| data.get("item"))
            .filter(|_| kind == Kind::Codex);
        let type_name = match (event_type, subtype) {
            (Some(a), Some(b)) if kind == Kind::Codex => Some(format!("{a}.{b}")),
            (Some(a), _) => Some(a.to_owned()),
            _ => None,
        };
        let turn = first([&data["turnId"], &data["turn_id"], &event["turn_id"]]).map(str::to_owned);
        if matches!(&sample.edge, Some((Edge::TurnStart, _))) {
            self.turn = turn.clone().or_else(|| {
                sample
                    .edge
                    .as_ref()
                    .and_then(|(_, id)| (!id.is_empty()).then(|| id.clone()))
            });
        }
        let fact_turn = turn.or_else(|| self.turn.clone());
        let mut call = None;
        let mut block = None;
        if kind == Kind::Claude {
            let is_assistant = event_type == Some("assistant");
            if let Some(blocks) = data["content"].as_array() {
                let offset = usize::from(is_assistant);
                if ordinal >= offset {
                    block = blocks
                        .iter()
                        .filter(|b| {
                            matches!(
                                (event_type, text(&b["type"])),
                                (Some("assistant"), Some("tool_use"))
                                    | (Some("user"), Some("tool_result"))
                            )
                        })
                        .nth(ordinal - offset);
                }
            }
        } else if kind == Kind::Antigravity && event_type == Some("PLANNER_RESPONSE") && ordinal > 0
        {
            call = event["tool_calls"]
                .as_array()
                .and_then(|calls| calls.get(ordinal - 1));
        }
        let edge_id = sample
            .edge
            .as_ref()
            .and_then(|(_, id)| (!id.is_empty()).then_some(id.as_str()));
        let id = edge_id
            .or_else(|| block.and_then(|b| first([&b["id"], &b["tool_use_id"]])))
            .or_else(|| {
                first([
                    &data["toolCallId"],
                    &data["call_id"],
                    &event["id"],
                    &event["uuid"],
                ])
            })
            .map(str::to_owned);
        let mut operation = None;
        let mut signals = Vec::new();

        let edge = sample.edge.as_ref().map(|(edge, _)| *edge);
        let fact_kind = if edge == Some(Edge::TurnStart) {
            FactKind::TurnStart
        } else if edge == Some(Edge::TurnEnd) {
            FactKind::TurnEnd
        } else if edge == Some(Edge::ToolStart) {
            let source = block
                .or(call)
                .or(item)
                .or_else(|| data.get("invocation"))
                .unwrap_or(data);
            let (action, key) = tool_action(source, data, item, sample.track);
            if let Some(id) = edge_id {
                self.pending
                    .entry(id.to_owned())
                    .and_modify(|previous| {
                        if *previous != key {
                            *previous = None;
                        }
                    })
                    .or_insert_with(|| key.clone());
            }
            if self.collect_signals {
                signals.extend(Signal::action(source, data, &action, edge_id.is_some()));
            }
            operation = key;
            action
        } else if edge == Some(Edge::ToolEnd) {
            operation = edge_id.and_then(|id| self.pending.remove(id)).flatten();
            let source = block.or(item).unwrap_or(data);
            if self.collect_signals {
                signals.push(Signal::result(source));
            }
            tool_result(source, sample.track)
        } else if kind == Kind::Copilot && event_type == Some("session.model_change") {
            FactKind::ModelChange
        } else if sample.track == Track::Compaction {
            FactKind::Compaction
        } else if sample.track == Track::Error {
            FactKind::Error {
                error: error_text(&data["error"])
                    .or_else(|| error_text(&data["message"]))
                    .or_else(|| error_text(&event["error"])),
            }
        } else if matches!(
            (kind, event_type, subtype),
            (Kind::Copilot, Some("permission.completed"), _)
                | (
                    Kind::Codex,
                    Some("event_msg"),
                    Some("approval_resolved" | "permission_resolved")
                )
        ) && data["blocked"] == true
            && matches!(
                first([&data["result"], &data["decision"], &data["status"]]),
                Some("denied" | "deny" | "rejected")
            )
        {
            FactKind::Result {
                success: Some(false),
                blocked: true,
                error: None,
            }
        } else {
            message_or_skill(kind, event, data, sample.track, ordinal)
        };
        if self.collect_signals
            && ordinal == 0
            && !matches!(edge, Some(Edge::ToolStart | Edge::ToolEnd))
        {
            signals = Signal::other(kind, event, data, edge, &fact_kind);
        }
        let model = if model_changed && ordinal == 0 {
            match kind {
                Kind::Copilot => first([&data["newModel"], &data["selectedModel"], &data["model"]]),
                Kind::Codex => first([&data["model"], &event["model"]]),
                Kind::Claude => text(&data["model"]),
                _ => text(&event["model"]),
            }
            .map(str::to_owned)
        } else {
            None
        };
        if edge == Some(Edge::TurnEnd) {
            self.turn = None;
        }
        Some(Box::new(Fact {
            signals,
            ordinal,
            kind: fact_kind,
            turn: fact_turn,
            operation,
            technical_type: type_name,
            technical_id: id,
            model,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn linked_operations_do_not_use_the_call_id_as_identity() {
        let mut story = Story::default();
        let start = |id| json!({"type":"tool.execution_start","data":{"toolCallId":id,"toolName":"view","arguments":{"path":"a.rs"}}});
        let begin = |id| Sample::new(Track::Tool, "view").edge(Edge::ToolStart, Some(id));
        let end = Sample::new(Track::Error, "error").edge(Edge::ToolEnd, Some("one"));
        let a = story
            .observe(Kind::Copilot, &start("one"), &begin("one"), 0, false)
            .unwrap();
        let b = story
            .observe(Kind::Copilot, &start("two"), &begin("two"), 0, false)
            .unwrap();
        let failure = story
            .observe(
                Kind::Copilot,
                &json!({"type":"tool.execution_complete","data":{"success":false}}),
                &end,
                0,
                false,
            )
            .unwrap();
        assert_eq!(a.operation, b.operation);
        assert_eq!(a.operation, failure.operation);
        assert!(matches!(
            failure.kind,
            FactKind::Result {
                success: Some(false),
                ..
            }
        ));
    }

    #[test]
    fn messages_require_attested_finality_and_ignore_thinking() {
        let mut story = Story::default();
        let sample = Sample::new(Track::Other, "message");
        let event = json!({"type":"assistant","message":{"content":[{"type":"thinking","thinking":"secret"},{"type":"text","text":"Bonjour"}]}});
        let fact = story
            .observe(Kind::Claude, &event, &sample, 0, false)
            .unwrap();
        assert!(
            matches!(fact.kind, FactKind::Assistant { text, final_attested: false, .. } if text == "Bonjour")
        );
    }

    #[test]
    fn codex_uses_only_attested_final_phase_and_turn() {
        let mut story = Story::default();
        let start = Sample::new(Track::Turn, "start").edge(Edge::TurnStart, Some("turn-1"));
        story.observe(
            Kind::Codex,
            &json!({"type":"event_msg","payload":{"type":"task_started","turn_id":"turn-1"}}),
            &start,
            0,
            false,
        );
        let event = json!({"type":"response_item","payload":{"type":"message","role":"assistant","phase":"final_answer","content":[{"type":"output_text","text":"Terminé"}]}});
        let fact = story
            .observe(
                Kind::Codex,
                &event,
                &Sample::new(Track::Other, "message"),
                0,
                false,
            )
            .unwrap();
        assert_eq!(fact.turn.as_deref(), Some("turn-1"));
        assert!(matches!(
            fact.kind,
            FactKind::Assistant {
                final_attested: true,
                ..
            }
        ));
    }

    #[test]
    fn antigravity_keeps_user_text_and_distinguishes_tool_ordinals() {
        let mut story = Story::default();
        let user = story
            .observe(
                Kind::Antigravity,
                &json!({"type":"USER_INPUT","text":"Corrige"}),
                &Sample::new(Track::Other, "message"),
                0,
                false,
            )
            .unwrap();
        assert!(matches!(user.kind, FactKind::User(text) if text == "Corrige"));
        let event = json!({"type":"PLANNER_RESPONSE","tool_calls":[{"name":"read_file","args":{"path":"a.rs"}},{"name":"run_command","args":{"command":"cargo test"}}]});
        let sample = Sample::new(Track::Tool, "tool").edge(Edge::ToolStart, Some("1-1"));
        let action = story
            .observe(Kind::Antigravity, &event, &sample, 2, false)
            .unwrap();
        assert!(
            matches!(action.kind, FactKind::Action { nature: ActionKind::Command, target: Some(target), .. } if target == "cargo test")
        );
    }
    #[test]
    fn model_change_is_metadata_and_refusal_alone_is_technical() {
        let mut story = Story::default();
        let sample = Sample::new(Track::Other, "event");
        let fact = story
            .observe(
                Kind::Copilot,
                &json!({"type":"session.model_change","data":{"newModel":"modele-b"}}),
                &sample,
                0,
                true,
            )
            .unwrap();
        assert_eq!(fact.model.as_deref(), Some("modele-b"));
        let refusal = story
            .observe(
                Kind::Copilot,
                &json!({"type":"permission.completed","data":{"result":"denied"}}),
                &sample,
                0,
                false,
            )
            .unwrap();
        assert!(matches!(refusal.kind, FactKind::Technical));
    }
    #[test]
    fn unknown_type_and_id_are_retained_without_a_claim() {
        let mut story = Story::default();
        let fact = story
            .observe(
                Kind::Antigravity,
                &json!({"type":"NEW_EVENT","id":"id"}),
                &Sample::new(Track::Other, "event"),
                0,
                false,
            )
            .unwrap();
        assert!(matches!(fact.kind, FactKind::Technical));
        assert_eq!(fact.technical_type.as_deref(), Some("NEW_EVENT"));
        assert_eq!(fact.technical_id.as_deref(), Some("id"));
    }
}
