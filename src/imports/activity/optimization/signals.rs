use super::{Call, Extension, Phase, Proof};
use crate::imports::{
    activity::{
        Edge, Event, Location, Trace,
        narrative::{ActionKind, FactKind},
    },
    index::Kind,
};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};

type Target = (Extension, Option<String>);

#[derive(Debug)]
pub(in crate::imports) enum Signal {
    Direct(Target, Phase),
    Start(Target, bool),
    Supplement(Call),
    End(Call),
    Request(Target),
    Decision(Option<Target>, Option<bool>),
}

fn identifier(value: &Value) -> Option<&str> {
    value
        .as_str()
        .filter(|s| !s.is_empty() && s.len() <= 160 && !s.contains(char::is_control))
}

fn mcp(data: &Value, name: &str) -> Option<Target> {
    let pair = name.strip_prefix("mcp__").and_then(|s| s.split_once("__"));
    let server = identifier(&data["mcpConfigServerName"])
        .or_else(|| identifier(&data["mcpServerName"]))
        .or_else(|| identifier(&data["server"]))
        .or_else(|| identifier(&data["namespace"])?.strip_prefix("mcp__"))
        .or_else(|| pair.map(|p| p.0))?;
    let tool = identifier(&data["mcpToolName"])
        .or_else(|| pair.map(|p| p.1))
        .unwrap_or(name);
    (!server.is_empty() && !tool.is_empty() && tool != "Outil")
        .then(|| (Extension::Mcp(server.into()), Some(tool.into())))
}

impl Signal {
    pub(in crate::imports::activity) fn action(
        source: &Value,
        data: &Value,
        action: &FactKind,
        identified: bool,
    ) -> Option<Self> {
        let FactKind::Action { nature, name, .. } = action else {
            return None;
        };
        if name.len() > 160 || name.contains(char::is_control) {
            return None;
        }
        let target = if let Some(hook) = identifier(&data["hookType"]) {
            (Extension::Hook(hook.into()), None)
        } else if let Some(pair) = mcp(source, name).or_else(|| mcp(data, name)) {
            pair
        } else {
            let extension = match nature {
                ActionKind::Skill => {
                    Extension::Skill(identifier(&source["input"]["skill"]).unwrap_or(name).into())
                }
                ActionKind::Agent => {
                    Extension::Agent(identifier(&data["agentName"]).unwrap_or(name).into())
                }
                _ if name != "Outil" && !name.is_empty() => Extension::Tool(name.clone()),
                _ => return None,
            };
            (extension, None)
        };
        Some(Self::Start(target, identified))
    }

    pub(in crate::imports::activity) fn supplement(
        &self,
        export: Self,
        millis: Option<u64>,
    ) -> Option<Self> {
        let Self::Start(native, true) = self else {
            return None;
        };
        let Self::Direct(target, Phase::Called(mut call)) = export else {
            return None;
        };
        call.millis = millis;
        (*native == target).then_some(Self::Supplement(call))
    }

    pub(in crate::imports) fn exported(
        session: &crate::imports::Session,
        failed: Option<bool>,
        timeout: bool,
        tokens: Option<u64>,
    ) -> Option<Self> {
        let target = if let Some((server, tool)) =
            session.mcp.invoked.first().and_then(|s| s.split_once('/'))
        {
            (Extension::Mcp(server.into()), Some(tool.into()))
        } else if let Some(name) = session.skills.invoked.first() {
            (Extension::Skill(name.clone()), None)
        } else {
            (
                Extension::Tool(session.tools.invoked.first()?.clone()),
                None,
            )
        };
        Some(Self::Direct(
            target,
            Phase::Called(Call {
                success: failed.map(|b| !b),
                timeout: match failed {
                    Some(false) => Some(false),
                    Some(true) if timeout => Some(true),
                    _ => None,
                },
                tokens,
                ..Call::default()
            }),
        ))
    }

    pub(in crate::imports::activity) fn result(source: &Value) -> Self {
        // Lire le code structuré avant la priorité donnée au texte dans l’historique.
        let code =
            identifier(&source["error"]["code"]).or_else(|| identifier(&source["error_code"]));
        Self::End(Call {
            timeout: match code {
                Some("ETIMEDOUT" | "DEADLINE_EXCEEDED") => Some(true),
                Some("ENOENT" | "EACCES" | "ECONNREFUSED" | "EINVAL") => Some(false),
                _ => None,
            },
            millis: source["durationMs"]
                .as_u64()
                .or_else(|| source["duration_ms"].as_u64()),
            tokens: source["outputTokens"]
                .as_u64()
                .or_else(|| source["output_tokens"].as_u64()),
            ..Call::default()
        })
    }

    pub(in crate::imports::activity) fn other(
        kind: Kind,
        event: &Value,
        data: &Value,
        edge: Option<Edge>,
        fact: &FactKind,
    ) -> Vec<Self> {
        let mut signals = Vec::new();
        let event_type = event["type"].as_str().unwrap_or_default();
        let subtype = data["type"].as_str().unwrap_or_default();
        let tokens = data["tokenCount"]
            .as_u64()
            .or_else(|| data["token_count"].as_u64());
        let mut direct = |extension, phase| signals.push(Self::Direct((extension, None), phase));
        match (kind, event_type, subtype) {
            (Kind::Copilot, "session.skills_loaded" | "session.mcp_servers_loaded", _) => {
                let skills = event_type == "session.skills_loaded";
                let entries = &data[if skills { "skills" } else { "servers" }];
                for entry in entries.as_array().into_iter().flatten() {
                    if let Some(name) = identifier(&entry["name"]) {
                        let extension = if skills {
                            Extension::Skill(name.into())
                        } else {
                            Extension::Mcp(name.into())
                        };
                        direct(extension, Phase::Available);
                    }
                }
            }
            (Kind::Copilot, "session.mcp_server_tools_loaded", _) => {
                if let Some(name) = identifier(&data["serverName"]) {
                    direct(Extension::Mcp(name.into()), Phase::Loaded(tokens));
                }
            }
            (Kind::Copilot, "skill.invoked", _) | (Kind::Codex, "event_msg", "skill_invoked") => {
                if let Some(name) = identifier(&data["name"]) {
                    let phase = if data["trigger"] == "context-load" {
                        Phase::Loaded(tokens)
                    } else {
                        Phase::Called(Call {
                            tokens,
                            ..Call::default()
                        })
                    };
                    direct(Extension::Skill(name.into()), phase);
                }
            }
            (Kind::Copilot, "subagent.started", _) => {
                if let Some(name) = identifier(&data["agentName"]) {
                    direct(
                        Extension::Agent(name.into()),
                        Phase::Called(Call::default()),
                    );
                }
            }
            _ if matches!(edge, Some(Edge::WaitStart | Edge::WaitEnd)) => {
                let target = identifier(&data["toolName"])
                    .or_else(|| identifier(&data["name"]))
                    .or_else(|| identifier(&data["mcpToolName"]))
                    .map(|name| {
                        mcp(data, name).unwrap_or_else(|| (Extension::Tool(name.into()), None))
                    });
                if edge == Some(Edge::WaitStart) {
                    signals.extend(target.map(Self::Request));
                } else {
                    let denied = matches!(fact, FactKind::Result { blocked: true, .. });
                    let approved = ["result", "decision", "status"].iter().any(|&key| {
                        matches!(data[key].as_str(), Some("approved" | "allow" | "allowed"))
                    });
                    signals.push(Self::Decision(
                        target,
                        if denied {
                            Some(true)
                        } else {
                            approved.then_some(false)
                        },
                    ));
                }
            }
            _ => {}
        }
        signals
    }
}

fn duration(event: &Event) -> Option<u64> {
    let span = event.span.as_ref()?;
    let ms = u64::try_from((span.end - span.start) / 1_000_000).ok()?;
    (ms > 0).then_some(ms)
}

impl Trace {
    pub(super) fn observations(&self) -> BTreeMap<Extension, Vec<Proof>> {
        let mut groups = BTreeMap::<_, Vec<_>>::new();
        let mut calls = HashSet::new();
        let mut decisions = HashMap::new();
        let mut requests = HashSet::new();
        let mut results = HashMap::new();
        let mut completed = HashMap::new();
        for (&end, &start) in &self.exchanges.calls {
            results.insert(start, end);
            let event = &self.events[start];
            if let Some(id) = event.fact.as_ref().and_then(|f| f.technical_id.as_deref()) {
                completed.insert((event.agent, id), start);
            }
        }
        for (i, event) in self.events.iter().enumerate() {
            let Some(fact) = &event.fact else { continue };
            let Some(id) = fact.technical_id.as_deref() else {
                continue;
            };
            for signal in &fact.signals {
                match signal {
                    Signal::Decision(_, blocked) => {
                        decisions.insert((event.agent, id), (i, *blocked));
                    }
                    Signal::Request(_) => {
                        requests.insert((event.agent, id));
                    }
                    _ => {}
                }
            }
        }
        for (i, event) in self.events.iter().enumerate() {
            let Some(fact) = &event.fact else { continue };
            let key = fact.technical_id.as_deref().map(|id| (event.agent, id));
            for signal in &fact.signals {
                let mut at = i;
                let (target, phase) = match signal {
                    Signal::Direct(target, phase) => {
                        let mut phase = *phase;
                        if let Phase::Called(call) = &mut phase {
                            call.millis = call.millis.or_else(|| duration(event));
                        }
                        (target, phase)
                    }
                    Signal::Start(target, identified) => {
                        let result = results.get(&i).filter(|_| *identified);
                        if *identified
                            && let Some(key) = key
                            && (completed.get(&key).is_some_and(|&start| start != i)
                                || !calls.insert(key))
                        {
                            continue;
                        }
                        let mut call = Call::default();
                        if let Some(&end) = result {
                            at = end;
                            let result = &self.events[end];
                            if let Some(fact) = &result.fact
                                && let FactKind::Result {
                                    success,
                                    blocked: false,
                                    ..
                                } = &fact.kind
                            {
                                if let Some(Signal::End(measures)) = fact.signals.first() {
                                    call = *measures;
                                }
                                call.success = *success;
                                call.timeout = match success {
                                    Some(true) => Some(false),
                                    Some(false) => call.timeout,
                                    None => None,
                                };
                                call.millis = call.millis.or_else(|| duration(result));
                                call.comparable = self.exchanges.comparable.contains(&end);
                                call.recovery = self
                                    .exchanges
                                    .recoveries
                                    .get(&end)
                                    .and_then(|&r| Location::of(&self.events[r]));
                            }
                        }
                        if let Some(Signal::Supplement(span)) = fact.signals.get(1) {
                            call.tokens = call.tokens.or(span.tokens);
                            call.millis = call.millis.or(span.millis);
                            call.success = call.success.or(span.success);
                            if call.success == span.success {
                                call.timeout = call.timeout.or(span.timeout);
                            }
                        }
                        (target, Phase::Called(call))
                    }
                    Signal::Request(target) => {
                        let decision = key
                            .and_then(|k| decisions.get(&k))
                            .filter(|(index, _)| self.events[*index].position > event.position);
                        if let Some(&(end, _)) = decision {
                            at = end;
                        }
                        (target, Phase::Permission(decision.and_then(|(_, v)| *v)))
                    }
                    Signal::Decision(Some(target), blocked)
                        if key.is_none_or(|k| !requests.contains(&k)) =>
                    {
                        (target, Phase::Permission(*blocked))
                    }
                    _ => continue,
                };
                let Some(location) = Location::of(&self.events[at]) else {
                    continue;
                };
                groups.entry(target.0.clone()).or_default().push(Proof {
                    agent: event.agent,
                    location,
                    tool: target.1.clone(),
                    phase,
                });
            }
        }
        groups
    }
}
