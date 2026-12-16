use super::{Edge, Kind, Sample, Trace, Track};
use serde_json::Value;
use std::{cmp::Reverse, collections::BTreeMap};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Category {
    System,
    Conversation,
    Definitions,
    Project,
    User,
    Skill,
    Mcp,
    Message,
    Call,
    Result,
    Summary,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Volume {
    Tokens(u64),
    Bytes(u64),
    Unknown,
}

impl Volume {
    fn rank(self) -> Option<u64> {
        match self {
            Self::Tokens(n) => Some(n),
            Self::Bytes(n) => Some(n.div_ceil(4)),
            Self::Unknown => None,
        }
    }
}

pub(crate) struct Group {
    pub category: Category,
    pub sources: Vec<(usize, Volume)>,
    pub observed: Option<u64>,
    pub partial: bool,
    pub snapshot: bool,
}

// Les montants du relevé forment une partition. Les événements du segment
// décrivent des opérations et ne s'ajoutent jamais à cette partition.
impl Trace {
    pub fn groups(&self, cursor: usize) -> Vec<Group> {
        use Category::*;
        let event = &self.events[cursor];
        let mut groups = BTreeMap::<Category, Vec<(usize, Volume)>>::new();
        if let Some(i) = self.reading_index(cursor) {
            let reading = self.events[i].context.as_ref().unwrap();
            for (category, tokens) in [System, Conversation, Definitions]
                .into_iter()
                .zip(reading.parts)
            {
                if let Some(n) = tokens {
                    groups
                        .entry(category)
                        .or_default()
                        .push((i, Volume::Tokens(n)));
                }
            }
        }
        if event.at.is_some()
            && let Some(history) = self.history(event.agent)
        {
            let start = history.segment_start(cursor);
            let indices = &history.contributions;
            let from = indices.partition_point(|&i| i < start);
            let end = indices.partition_point(|&i| i <= cursor);
            for &i in &indices[from..end] {
                for &(category, volume) in &self.evidence[self.events[i].contributions.clone()] {
                    groups.entry(category).or_default().push((i, volume));
                }
            }
        }
        let mut result = Vec::new();
        for (category, mut sources) in groups {
            sources.sort_by_key(|(_, volume)| Reverse(volume.rank()));
            let mut observed = None;
            let mut partial = false;
            for (_, volume) in &sources {
                if let Volume::Tokens(n) = volume {
                    observed = n.checked_add(observed.unwrap_or(0));
                    if observed.is_none() {
                        partial = true;
                        break;
                    }
                } else {
                    partial = true;
                }
            }
            result.push(Group {
                category,
                sources,
                observed,
                partial,
                snapshot: matches!(category, Conversation | Definitions)
                    || (category == System
                        && self
                            .reading(cursor)
                            .is_some_and(|(_, r)| r.parts[0].is_some())),
            });
        }
        result.sort_by_key(|g| Reverse(g.observed.or_else(|| g.sources[0].1.rank())));
        result
    }
}

pub(super) fn collect(
    kind: Kind,
    record: &Value,
    sample: &Sample,
    evidence: &mut Vec<(Category, Volume)>,
) {
    if kind == Kind::Codex && record["type"] == "turn_context" {
        for (field, category) in [
            ("project_instructions", Category::Project),
            ("user_instructions", Category::User),
        ] {
            if let Some(n) = text_bytes(&record["payload"][field]) {
                evidence.push((category, Volume::Bytes(n)));
            }
        }
    } else {
        evidence.extend(decode(kind, record, sample));
    }
}

fn decode(kind: Kind, record: &Value, sample: &Sample) -> Option<(Category, Volume)> {
    use Category::*;
    let data = &record["data"];
    let payload = &record["payload"];
    let event = record["type"].as_str()?;
    let subtype = payload["type"].as_str().unwrap_or_default();
    let (category, tokens, text) = match (kind, event, subtype) {
        (Kind::Copilot, "skill.invoked", _) => (Skill, &data["tokenCount"], &data["content"]),
        (Kind::Copilot, "session.mcp_server_tools_loaded", _) => {
            (Mcp, &data["tokenCount"], &Value::Null)
        }
        (Kind::Copilot, "user.message" | "assistant.message", _) => {
            (Message, &data["tokenCount"], &data["content"])
        }
        (Kind::Copilot, "tool.execution_complete", _) => (
            Result,
            &data["outputTokens"],
            data["result"]
                .get("content")
                .unwrap_or(&data["result"]["detailedContent"]),
        ),
        (Kind::Copilot, "session.compaction_complete", _) if data["summary"].is_string() => {
            (Summary, &Value::Null, &data["summary"])
        }
        (Kind::Codex, "event_msg", "skill_invoked") => {
            (Skill, &payload["token_count"], &payload["content"])
        }
        (Kind::Codex, "response_item", "message") => {
            let category = match payload["role"].as_str() {
                Some("system") => System,
                Some("user" | "assistant") => Message,
                _ => Other,
            };
            (category, &payload["token_count"], &payload["content"])
        }
        (Kind::Codex, "event_msg", "exec_command_end") => (
            Result,
            &payload["output_tokens"],
            &payload["aggregated_output"],
        ),
        (Kind::Codex, "response_item", "function_call_output" | "custom_tool_call_output") => {
            (Result, &payload["output_tokens"], &payload["output"])
        }
        (Kind::Codex, "compacted", _) if payload["message"].is_string() => {
            (Summary, &Value::Null, &payload["message"])
        }
        (Kind::Claude, "user" | "assistant", _) if sample.edge.is_none() => {
            (Message, &Value::Null, &record["message"]["content"])
        }
        (Kind::Antigravity, "USER_INPUT", _) => (Message, &Value::Null, &record["text"]),
        _ if sample.track == Track::Skill => (Skill, &Value::Null, &Value::Null),
        _ => match sample.edge.as_ref()?.0 {
            Edge::ToolStart => (Call, &Value::Null, &payload["arguments"]),
            Edge::ToolEnd => (Result, &Value::Null, &Value::Null),
            _ => return None,
        },
    };
    let volume = if let Some(tokens) = tokens.as_u64() {
        Volume::Tokens(tokens)
    } else if let Some(bytes) = text_bytes(text) {
        Volume::Bytes(bytes)
    } else {
        Volume::Unknown
    };
    Some((category, volume))
}

fn text_bytes(value: &Value) -> Option<u64> {
    if let Some(text) = value.as_str() {
        return Some(text.len() as u64);
    }
    // Un bloc non textuel empêche d'estimer le message entier.
    let blocks = value.as_array()?.iter();
    if blocks.len() == 0 {
        return None;
    }
    blocks
        .map(|b| b["text"].as_str().map(|s| s.len() as u64))
        .sum()
}
