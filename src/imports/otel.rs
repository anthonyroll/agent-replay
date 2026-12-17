use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use super::activity::optimization::Signal;
use super::time;
use super::{Origin, Session, Systems};

#[derive(Default)]
pub(super) struct Reader {
    // Horaires exacts seulement pour la relecture détaillée, hors index.
    times: Option<Vec<(Option<String>, Option<String>)>>,
    trace_sessions: BTreeMap<String, BTreeSet<String>>,
    links: BTreeMap<(String, String), Link>,
    pending: Vec<Span>,
    missing_trace: bool,
    pub(super) system: Systems,
}

struct Link {
    parent: Option<String>,
    agent: bool,
    index: usize,
}

// Conserver uniquement les métadonnées utiles jusqu’au rattachement des spans.
struct Span {
    trace: String,
    id: Option<String>,
    session: Option<String>,
    facts: Session,
    operation: Operation,
    failed: Option<bool>,
    timeout: bool,
    skills: Vec<Option<u64>>,
}

#[derive(Default)]
struct Owner {
    root: String,
    missing_parent: Option<String>,
    child: Option<String>,
    parent: Option<String>,
}

enum Operation {
    Chat {
        compact: bool,
        input: Option<u64>,
        output: Option<u64>,
        billed: Option<u64>,
    },
    Tool {
        id: Option<String>,
        bytes: Option<u64>,
        tokens: Option<u64>,
        saved: Option<u64>,
    },
    Agent {
        input: Option<u64>,
        output: Option<u64>,
    },
    Other,
}

impl Reader {
    pub(super) fn detailed() -> Self {
        Self {
            times: Some(Vec::new()),
            ..Self::default()
        }
    }

    pub(super) fn push(&mut self, record: &Value) {
        if let Some(resources) = record["resourceSpans"].as_array() {
            for resource in resources {
                for scope in array(&resource["scopeSpans"]) {
                    for span in array(&scope["spans"]) {
                        self.span(span, &resource["resource"]["attributes"]);
                    }
                }
            }
        } else if record["type"] == "span"
            || (record.get("type").is_none() && record.get("name").is_some())
        {
            self.span(
                record.get("data").unwrap_or(record),
                &record["resource"]["attributes"],
            );
        }
    }

    fn span(&mut self, span: &Value, resource: &Value) {
        let attrs = &span["attributes"];
        let trace = span["traceId"]
            .as_str()
            .or_else(|| span["context"]["traceId"].as_str())
            .filter(|s| !s.is_empty());
        let session = session_id(attrs).or_else(|| session_id(resource));
        if let Some(id) = session {
            if let Some(trace) = trace {
                self.trace_sessions
                    .entry(trace.into())
                    .or_default()
                    .insert(id.into());
            }
        } else if trace.is_none() {
            self.missing_trace = true;
            return;
        }
        let operation = field(attrs, "gen_ai.operation.name")
            .or_else(|| span["name"].as_str()?.split_whitespace().next());
        let id = span["spanId"]
            .as_str()
            .or_else(|| span["context"]["spanId"].as_str())
            .filter(|s| !s.is_empty());
        let trace = trace.or(session).unwrap();
        if let Some(id) = id {
            let key = (trace.to_owned(), id.to_owned());
            if let Some(link) = self.links.get(&key) {
                let facts = &mut self.pending[link.index].facts;
                facts.systems = facts.systems.union(self.system);
                return;
            }
            let parent = span["parentSpanId"]
                .as_str()
                .or_else(|| span["parentSpanContext"]["spanId"].as_str())
                .filter(|s| !s.is_empty() && *s != "0000000000000000");
            self.links.insert(
                key,
                Link {
                    parent: parent.map(str::to_owned),
                    agent: operation == Some("invoke_agent"),
                    index: self.pending.len(),
                },
            );
        }
        let number = |key| {
            attribute(attrs, key).and_then(|v| v.as_u64().or_else(|| v.as_str()?.parse().ok()))
        };
        let input = number("gen_ai.usage.input_tokens");
        let output = number("gen_ai.usage.output_tokens");
        let failed = match &span["status"]["code"] {
            v if v == 2 || v == "STATUS_CODE_ERROR" || v == "ERROR" => Some(true),
            v if v == 1 || v == "STATUS_CODE_OK" || v == "OK" => Some(false),
            _ if field(attrs, "error.type").is_some() => Some(true),
            _ => None,
        };
        let mut facts = Session {
            systems: self.system,
            ..Session::default()
        };
        let target = &mut facts;

        if let Some(start) = field(attrs, "session.start_time")
            .or_else(|| span["startTime"].as_str())
            .map(str::to_owned)
            .or_else(|| unix_start(span))
            && (target.started_at.is_empty() || start < target.started_at)
        {
            target.started_at = start;
        }
        let start = record_span_time(target, span, "startTime", "startTimeUnixNano");
        let end = record_span_time(target, span, "endTime", "endTimeUnixNano");
        if let Some(times) = &mut self.times {
            times.push((start, end));
        }
        match operation {
            Some("chat" | "invoke_agent") => {
                if let Some(model) = field(attrs, "gen_ai.response.model")
                    .or_else(|| field(attrs, "gen_ai.request.model"))
                {
                    target.models.insert(model.into());
                }
            }
            Some("execute_tool") => {
                if let Some(tool) = field(attrs, "gen_ai.tool.name") {
                    target.tools.invoked.insert(tool.into());
                }
                let server = field(attrs, "github.copilot.tool.parameters.mcp_server_name")
                    .or_else(|| field(attrs, "mcp.server.name"));
                let tool = field(attrs, "github.copilot.tool.parameters.mcp_tool_name")
                    .or_else(|| field(attrs, "mcp.tool.name"));
                if let Some(server) = server {
                    let tool = tool.or_else(|| field(attrs, "gen_ai.tool.name"));
                    target.mcp.invoked.insert(
                        tool.map_or_else(|| server.to_owned(), |t| format!("{server}/{t}")),
                    );
                } else if let Some(tool) = tool {
                    target.mcp.invoked.insert(tool.into());
                }
                if let Some(skill) = field(attrs, "github.copilot.tool.parameters.skill_name")
                    .or_else(|| field(attrs, "gen_ai.skill.name"))
                {
                    target.skills.invoked.insert(skill.into());
                }
            }
            _ => {}
        }

        if let Some(value) = attribute(attrs, "gen_ai.tool.definitions") {
            let decoded = value
                .as_str()
                .and_then(|s| serde_json::from_str::<Value>(s).ok());
            for definition in array(decoded.as_ref().unwrap_or(value)) {
                if let Some(name) = definition["name"]
                    .as_str()
                    .or_else(|| definition["function"]["name"].as_str())
                {
                    target.tools.available.insert(name.into());
                }
            }
        }
        let mut skills = Vec::new();
        for event in array(&span["events"]) {
            let attrs = &event["attributes"];
            if let Some(timestamp) =
                time::unix_time(&event["time"]).or_else(|| time::unix_nanos(&event["timeUnixNano"]))
            {
                target.record_activity_utc(&timestamp);
            }
            if event["name"] == "github.copilot.skill.invoked"
                && let Some(skill) = field(attrs, "gen_ai.skill.name")
                    .or_else(|| field(attrs, "github.copilot.skill.name"))
            {
                skills.push(
                    attribute(attrs, "github.copilot.skill.tokens")
                        .and_then(|v| v.as_u64().or_else(|| v.as_str()?.parse().ok())),
                );
                if field(attrs, "github.copilot.skill.trigger") == Some("context-load") {
                    target.skills.loaded.insert(skill.into());
                } else {
                    target.skills.invoked.insert(skill.into());
                }
            }
        }
        let operation = match operation {
            Some("chat") => Operation::Chat {
                compact: field(attrs, "github.copilot.request.type") == Some("compaction"),
                input,
                output,
                billed: number("gen_ai.usage.billed_tokens"),
            },
            Some("invoke_agent") => Operation::Agent { input, output },
            Some("execute_tool") => Operation::Tool {
                id: field(attrs, "gen_ai.tool.call.id").map(str::to_owned),
                bytes: attribute(attrs, "gen_ai.tool.call.result")
                    .and_then(Value::as_str)
                    .map(|s| s.len() as u64),
                tokens: number("gen_ai.tool.output_tokens"),
                saved: number("rtk.saved_tokens"),
            },
            _ => Operation::Other,
        };
        self.pending.push(Span {
            trace: trace.into(),
            id: id.map(str::to_owned),
            session: session.map(str::to_owned),
            facts,
            operation,
            failed,
            timeout: matches!(
                field(attrs, "error.type"),
                Some("ETIMEDOUT" | "DEADLINE_EXCEEDED")
            ),
            skills,
        });
    }

    pub(super) fn has_unassigned_spans(&self) -> bool {
        self.missing_trace
            || self.pending.iter().any(|span| {
                span.session.is_none()
                    && self
                        .trace_sessions
                        .get(&span.trace)
                        .is_none_or(|ids| ids.len() != 1)
            })
    }

    // L’invocation la plus proche identifie le fil. L’invocation englobante
    // identifie son parent, même si des spans d’outil les séparent.
    fn owner(&self, span: &Span) -> Option<Owner> {
        let mut owner = Owner {
            root: self.assigned(span)?.clone(),
            ..Default::default()
        };
        let Some(mut id) = span.id.as_ref() else {
            return Some(owner);
        };
        let mut seen = BTreeSet::new();
        let mut highest = None;
        loop {
            if !seen.insert(id) {
                // Un cycle ne désigne aucune racine légitime.
                highest = owner.child.clone();
                break;
            }
            let Some(link) = self.links.get(&(span.trace.clone(), id.clone())) else {
                break;
            };
            let Some(parent) = &link.parent else {
                return Some(owner);
            };
            if link.agent {
                let name = format!("{}-{id}", span.trace);
                if owner.child.is_none() {
                    owner.child = Some(name.clone());
                } else if owner.parent.is_none() {
                    owner.parent = Some(name.clone());
                }
                highest = Some(name);
            }
            id = parent;
        }
        if let Some(highest) = highest {
            owner.root = highest;
            owner.missing_parent = Some(format!("{}-{id}", span.trace));
            if owner.child.as_ref() == Some(&owner.root) {
                owner.child = None;
            }
        }
        Some(owner)
    }

    fn assigned<'a>(&'a self, span: &'a Span) -> Option<&'a String> {
        span.session.as_ref().or_else(|| {
            let ids = self.trace_sessions.get(&span.trace)?;
            (ids.len() == 1).then(|| ids.first()).flatten()
        })
    }

    pub(super) fn activity(
        &self,
        mut emit: impl FnMut(
            &str,
            Option<&str>,
            Option<&str>,
            Option<&str>,
            super::activity::Track,
            Option<&str>,
            Option<Signal>,
        ),
    ) {
        use super::activity::Track;
        let Some(times) = &self.times else { return };
        for (span, (start, end)) in self.pending.iter().zip(times) {
            let Some(owner) = self.owner(span) else {
                continue;
            };
            let track = match span.operation {
                Operation::Other => continue,
                _ if span.failed == Some(true) => Track::Error,
                Operation::Chat { compact: true, .. } => Track::Compaction,
                Operation::Tool { .. } if !span.facts.mcp.invoked.is_empty() => Track::Mcp,
                Operation::Tool { .. } => Track::Tool,
                _ => Track::Turn,
            };
            let (id, signal) = match &span.operation {
                Operation::Tool { id, tokens, .. } => (
                    id.as_deref(),
                    Signal::exported(&span.facts, span.failed, span.timeout, *tokens),
                ),
                _ => (None, None),
            };
            emit(
                &owner.root,
                owner.child.as_deref(),
                start.as_deref(),
                end.as_deref(),
                track,
                id,
                signal,
            );
        }
    }

    pub(super) fn finish(mut self) -> Vec<Session> {
        let mut sessions = BTreeMap::new();
        for span in std::mem::take(&mut self.pending) {
            let Some(owner) = self.owner(&span) else {
                continue;
            };
            let orphan = owner.missing_parent;
            let root = sessions
                .entry((owner.root.clone(), orphan.is_some()))
                .or_insert_with(|| Session {
                    id: owner.root,
                    origin: if orphan.is_some() {
                        Origin::Agent
                    } else {
                        Origin::Copilot
                    },
                    parent_id: orphan,
                    otel: true,
                    ..Session::default()
                });
            let target = if let Some(child) = owner.child {
                let index = root
                    .agents
                    .iter()
                    .position(|a| a.id == child)
                    .unwrap_or_else(|| {
                        root.agents.push(Session {
                            id: child,
                            parent_id: Some(owner.parent.unwrap_or_else(|| root.id.clone())),
                            origin: Origin::Agent,
                            otel: true,
                            ..Session::default()
                        });
                        root.agents.len() - 1
                    });
                &mut root.agents[index]
            } else {
                root
            };
            let stats = &mut target.stats;
            stats.record(span.facts.models.first().map(String::as_str));
            stats.incomplete |= span.id.is_none();
            for tokens in span.skills {
                stats.costs.skills.record(tokens, None);
            }
            match span.operation {
                Operation::Tool {
                    id,
                    bytes,
                    tokens,
                    saved,
                } => {
                    stats.call(id.as_deref(), span.failed);
                    stats
                        .costs
                        .output_measures(id.as_deref(), tokens, bytes, saved);
                }
                Operation::Chat {
                    input,
                    output,
                    compact,
                    billed,
                } => {
                    stats.usage(input, output);
                    stats.costs.billing(billed);
                    if compact {
                        stats
                            .costs
                            .compact
                            .record(super::costs::token_sum(input, output), None);
                        stats.compact(Some(&span.facts.started_at));
                        let event = stats.compactions.last_mut().unwrap();
                        event.model = span.facts.models.first().cloned();
                        event.status = match span.failed {
                            Some(true) => "Échec",
                            Some(false) => "Terminé",
                            None => "Résultat inconnu",
                        }
                        .into();
                    }
                    if span.failed == Some(true) {
                        stats.error();
                    }
                }
                Operation::Agent { input, output } => {
                    stats.turn(None);
                    stats.agent_usage(input, output);
                }
                Operation::Other => {}
            }
            target.merge(span.facts);
        }
        for session in sessions.values_mut() {
            session.stats.resolve_usage(!session.agents.is_empty());
            let parents: BTreeSet<_> = session
                .agents
                .iter()
                .filter_map(|s| s.parent_id.clone())
                .collect();
            for child in &mut session.agents {
                child.stats.resolve_usage(parents.contains(&child.id));
            }
        }
        sessions.into_values().collect()
    }
}

fn record_span_time(
    target: &mut Session,
    span: &Value,
    time_key: &str,
    nanos_key: &str,
) -> Option<String> {
    let timestamp =
        time::unix_time(&span[time_key]).or_else(|| time::unix_nanos(&span[nanos_key]))?;
    target.record_activity_utc(&timestamp);
    Some(timestamp)
}

// Le fichier Copilot CLI stocke [secondes, nanosecondes]. OTLP utilise des nanosecondes Unix.
fn unix_start(span: &Value) -> Option<String> {
    let value = time::unix_time(&span["startTime"])
        .or_else(|| time::unix_nanos(&span["startTimeUnixNano"]))?;
    Some(format!("{}Z", &value[..19]))
}

fn array(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or_default()
}

fn session_id(attrs: &Value) -> Option<&str> {
    field(attrs, "gen_ai.conversation.id").or_else(|| field(attrs, "github.copilot.session_id"))
}

fn field<'a>(attrs: &'a Value, key: &str) -> Option<&'a str> {
    attribute(attrs, key)?
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

// L’export fichier utilise un objet. OTLP JSON emploie une liste de couples clé/valeur.
fn attribute<'a>(attrs: &'a Value, key: &str) -> Option<&'a Value> {
    attrs.get(key).or_else(|| {
        let entry = array(attrs).iter().find(|item| item["key"] == key)?;
        entry["value"]
            .get("stringValue")
            .or_else(|| entry["value"].get("intValue"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(record: Value) -> Option<Session> {
        let mut reader = Reader::default();
        reader.push(&record);
        reader.finish().into_iter().next()
    }

    #[test]
    fn nested_chat_belongs_to_the_agent_even_when_exported_before_its_parents() {
        let mut reader = Reader::default();
        for value in [
            serde_json::json!({"traceId":"t","spanId":"chat","parentSpanId":"a","name":"chat","attributes":{"gen_ai.usage.input_tokens":12,"gen_ai.usage.output_tokens":3,"gen_ai.usage.billed_tokens":11,"gen_ai.request.model":"m","github.copilot.request.type":"compaction"}}),
            serde_json::json!({"traceId":"t","spanId":"a","parentSpanId":"root","name":"invoke_agent"}),
            serde_json::json!({"traceId":"t","spanId":"root","name":"invoke_agent","attributes":{"gen_ai.conversation.id":"s"}}),
        ] {
            reader.push(&value);
        }
        let root = reader.finish().remove(0);
        assert_eq!(root.stats.input.value, None);
        assert!(root.stats.compactions.is_empty());
        assert_eq!(root.stats.costs.compact.count, 0);
        assert_eq!(root.agents[0].stats.costs.compact.tokens.value, Some(15));
        assert_eq!(root.agents[0].stats.costs.billed.value, Some(11));
        assert_eq!(root.agents[0].stats.input.value, Some(12));
        assert_eq!(
            root.agents[0].stats.compactions[0].model.as_deref(),
            Some("m")
        );
    }

    #[test]
    fn parses_flat_span_and_attributes_object() {
        let session = session(serde_json::json!({
            "type": "span",
            "traceId": "trace-a",
            "spanId": "span-a",
            "name": "chat gpt-test",
            "attributes": {
                "gen_ai.operation.name": "chat",
                "gen_ai.conversation.id": "session-a",
                "gen_ai.request.model": "model-a"
            }
        }))
        .unwrap();
        assert_eq!(session.id, "session-a");
        assert!(session.otel);
        assert_eq!(session.models, BTreeSet::from(["model-a".to_owned()]));
    }

    #[test]
    fn parses_otlp_batch_and_key_value_string_value() {
        let session = session(serde_json::json!({
            "resourceSpans": [{
                "resource": { "attributes": [{
                    "key": "gen_ai.conversation.id",
                    "value": { "stringValue": "session-b" }
                }]},
                "scopeSpans": [{ "spans": [{
                    "traceId": "trace-b",
                    "spanId": "span-b",
                    "name": "chat model-b",
                    "attributes": [
                        {"key":"gen_ai.operation.name","value":{"stringValue":"chat"}},
                        {"key":"gen_ai.response.model","value":{"stringValue":"model-b"}}
                    ]
                }]}]
            }]
        }))
        .unwrap();
        assert_eq!(session.id, "session-b");
        assert!(session.models.contains("model-b"));
    }

    #[test]
    fn defers_trace_attribution_until_root_session_arrives() {
        let mut reader = Reader::default();
        reader.push(&serde_json::json!({
            "name":"execute_tool readFile", "traceId":"trace-c", "spanId":"child",
            "attributes":{"gen_ai.operation.name":"execute_tool","gen_ai.tool.name":"readFile"}
        }));
        reader.push(&serde_json::json!({
            "name":"invoke_agent", "traceId":"trace-c", "spanId":"root",
            "attributes":{"gen_ai.conversation.id":"session-c"}
        }));
        let sessions = reader.finish();
        assert_eq!(sessions.len(), 1);
        assert!(sessions[0].tools.invoked.contains("readFile"));
    }

    #[test]
    fn recognizes_skill_invocation_event_and_mcp_only_when_explicit() {
        let session = session(serde_json::json!({
            "name":"execute_tool search_issues", "traceId":"trace-d", "spanId":"span-d",
            "attributes": {
                "gen_ai.conversation.id":"session-d",
                "gen_ai.operation.name":"execute_tool",
                "gen_ai.tool.name":"search_issues",
                "github.copilot.tool.parameters.mcp_server_name":"github",
                "github.copilot.tool.parameters.mcp_tool_name":"search_issues"
            },
            "events":[{"name":"github.copilot.skill.invoked","attributes":[
                {"key":"github.copilot.skill.name","value":{"stringValue":"review"}}
            ]}]
        }))
        .unwrap();
        assert!(session.skills.invoked.contains("review"));
        assert!(session.mcp.invoked.contains("github/search_issues"));
    }

    #[test]
    fn definitions_contribute_only_tool_names_and_content_is_not_retained() {
        let session = session(serde_json::json!({
            "type":"span", "traceId":"trace-e", "spanId":"span-e",
            "attributes": {
                "gen_ai.conversation.id":"session-e",
                "gen_ai.tool.definitions":"[{\"name\":\"readFile\",\"description\":\"secret details\",\"parameters\":{}}]"
            }
        }))
        .unwrap();
        assert!(session.tools.available.contains("readFile"));
        assert_eq!(session.tools.available.len(), 1);
    }

    #[test]
    fn ignores_records_without_explicit_session_and_metrics() {
        let mut reader = Reader::default();
        reader.push(&serde_json::json!({
            "name":"chat model", "traceId":"orphan", "attributes":{"gen_ai.operation.name":"chat"}
        }));
        reader.push(&serde_json::json!({"type":"metric","name":"metric","traceId":"ignored"}));
        reader.push(&serde_json::json!({"resourceMetrics":[]}));
        assert!(reader.has_unassigned_spans());
        assert!(reader.finish().is_empty());
    }

    #[test]
    fn does_not_attach_unattributed_spans_to_ambiguous_trace() {
        let mut reader = Reader::default();
        reader.push(&serde_json::json!({"name":"execute_tool x","traceId":"shared","spanId":"child","attributes":{"gen_ai.operation.name":"execute_tool","gen_ai.tool.name":"x"}}));
        for id in ["session-one", "session-two"] {
            reader.push(&serde_json::json!({"name":"invoke_agent","traceId":"shared","spanId":id,"attributes":{"gen_ai.conversation.id":id}}));
        }
        let sessions = reader.finish();
        assert_eq!(sessions.len(), 2);
        assert!(
            sessions
                .iter()
                .all(|session| session.tools.invoked.is_empty())
        );
    }

    #[test]
    fn normalizes_cli_and_otlp_times_in_utc() {
        for span in [
            serde_json::json!({"startTime":[1709208000,100]}),
            serde_json::json!({"startTimeUnixNano":"1709208000100000000"}),
        ] {
            assert_eq!(unix_start(&span).as_deref(), Some("2024-02-29T12:00:00Z"));
        }
        assert_eq!(
            unix_start(&serde_json::json!({"startTime":[u64::MAX,0]})),
            None
        );
    }

    #[test]
    fn prefers_explicit_session_time_to_operation_time() {
        let session = session(serde_json::json!({
            "name":"invoke_agent", "traceId":"trace-f", "spanId":"span-f",
            "startTime":[1780000000,123],
            "attributes":{"gen_ai.conversation.id":"session-f","session.start_time":"2026-05-01T10:00:00Z"}
        }))
        .unwrap();
        assert_eq!(session.started_at, "2026-05-01T10:00:00Z");
    }

    #[test]
    fn activity_uses_latest_span_end_and_dated_event() {
        let mut reader = Reader::default();
        for (start, end) in [
            ("2026-12-10T09:00:00Z", "2026-12-10T09:10:00Z"),
            ("2026-12-10T09:20:00Z", "2026-12-10T09:25:00Z"),
            ("2026-12-10T09:01:00Z", "2026-12-10T09:02:00Z"),
        ] {
            reader.push(&serde_json::json!({
                "type":"span", "traceId":"trace-activity", "spanId":start,
                "startTime":start, "endTime":end,
                "attributes":{"gen_ai.conversation.id":"session-activity"}
            }));
        }
        reader.push(&serde_json::json!({
            "type":"span", "traceId":"trace-activity", "spanId":"last-event",
            "startTime":"2026-12-10T09:03:00Z",
            "events":[{"time":"2026-12-10T09:27:00Z","name":"event"}],
            "attributes":{"gen_ai.conversation.id":"session-activity"}
        }));
        let session = reader.finish().remove(0);
        assert_eq!(session.started_at, "2026-12-10T09:00:00Z");
        assert_eq!(session.activity_at(), "2026-12-10T09:27:00.000000000Z");
    }
}
