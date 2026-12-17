use super::*;
use crate::imports::{Fixtures, Harness, Sources};
use serde_json::{Value, json};

fn read(logs: Vec<Vec<Value>>, export: Option<Value>) -> Report {
    let dir = Fixtures::new();
    let mut args = Vec::new();
    for (i, lines) in logs.into_iter().enumerate() {
        let path = dir.0.join(format!("session-{i}.jsonl"));
        let start = json!({"type":"session.start","data":{"sessionId":format!("s{i}")}});
        let log = std::iter::once(start)
            .chain(lines)
            .map(|mut line| {
                line["timestamp"] = "2026-12-10T12:00:01Z".into();
                line.to_string()
            })
            .collect::<Vec<_>>()
            .join("\n");
        std::fs::write(&path, log).unwrap();
        args.extend(["--copilot".into(), path.display().to_string()]);
    }
    if let Some(span) = export {
        let path = dir.0.join("otel.jsonl");
        std::fs::write(&path, span.to_string()).unwrap();
        args.extend(["--otel".into(), path.display().to_string()]);
    }
    let lib = Sources::parse(args.into_iter())
        .unwrap()
        .load(Harness::Copilot);
    assert!(
        !serde_json::to_string(&lib.sessions)
            .unwrap()
            .contains("SECRET")
    );
    let selected = lib.sessions.iter().enumerate().map(|(i, s)| Selected {
        harness: Harness::Copilot,
        session: i,
        project: None,
        day: None,
        request: lib.extension_request(s, &s.id),
    });
    Report::read(selected, &Default::default())
}

fn start(id: &str) -> Value {
    json!({"type":"tool.execution_start","data":{"toolCallId":id,"toolName":"search","mcpServerName":"catalogue","arguments":{"query":"SECRET"}}})
}

fn ok(id: &str) -> Value {
    json!({"type":"tool.execution_complete","data":{"toolCallId":id,"success":true,"result":{"content":"timeout"}}})
}

#[test]
fn only_identified_uninvoked_loads_contribute_to_the_hypothesis() {
    let load = json!({"type":"session.mcp_server_tools_loaded","data":{"serverName":"catalogue","tokenCount":300}});
    let report = read(
        vec![
            vec![load.clone(), start("a"), ok("a")],
            vec![load.clone()],
            vec![load],
            vec![],
        ],
        None,
    );
    let g = &report.groups[0];
    assert_eq!((g.invoked, g.sessions.len(), g.unknown), (1, 3, 1));
    assert_eq!(g.potential, [300, 300]);
    assert_eq!(g.potential_tokens, 600);
}

fn failed(id: &str, ms: u64) -> Value {
    json!({"type":"tool.execution_complete","data":{"toolCallId":id,"success":false,"durationMs":ms,"error":{"code":"ETIMEDOUT","message":"SECRET"}}})
}

fn failures(duration: bool) -> Report {
    let mut child = start("a");
    child["agentId"] = "enfant".into();
    let mut error = failed("a", 200);
    error["agentId"] = "enfant".into();
    if !duration {
        error["data"]["durationMs"] = Value::Null;
    }
    let span = json!({"type":"span","traceId":"t","spanId":"1","name":"execute_tool search","status":{"code":2},
        "attributes":{"gen_ai.conversation.id":"s0","gen_ai.tool.call.id":"a","mcp.server.name":"catalogue","mcp.tool.name":"search","error.type":"ETIMEDOUT"}});
    read(
        vec![
            vec![
                json!({"type":"user.message","data":{"content":"Cherche"}}),
                start("a"),
                failed("a", 120),
                start("b"),
                failed("b", 180),
                start("c"),
                ok("c"),
            ],
            vec![child, error, start("a"), ok("a")],
            vec![start("a"), ok("a")],
            vec![start("a")],
        ],
        Some(span),
    )
}

#[test]
fn recurrent_failures_preserve_attempts_and_only_link_the_same_operation_in_its_thread() {
    let report = failures(true);
    assert_eq!(report.affected, 2);
    assert!(!format!("{report:?}").contains("SECRET"));
    let g = &report.groups[0];
    let patterns = &g.tools[&Some("search".into())];
    let t = &patterns.timeout;
    assert_eq!((t.events, t.observed, t.evaluated, t.unknown), (3, 2, 3, 1));
    assert_eq!(patterns.recovered.observed, 1);
    assert_eq!(g.counts.successes, 3);
    assert_eq!(g.counts.failures.millis, 500);
    let child = g
        .sessions
        .iter()
        .flat_map(|s| &s.proofs)
        .find(|p| p.agent.is_some())
        .unwrap();
    assert!(matches!(
        child.phase,
        Phase::Called(Call {
            success: Some(false),
            recovery: None,
            ..
        })
    ));
    let partial = failures(false);
    let measured = &partial.groups[0].counts.failures;
    assert_eq!(
        (measured.millis, measured.timed, measured.calls),
        (300, 2, 3)
    );
}

#[test]
fn blocking_requires_a_decision_and_a_generic_failure_does_not_establish_a_timeout() {
    let ask = json!({"type":"permission.requested","data":{"requestId":"x","mcpServerName":"catalogue","toolName":"search"}});
    let deny = json!({"type":"permission.completed","data":{"requestId":"x","result":"denied","blocked":true}});
    let generic = json!({"type":"tool.execution_complete","data":{"toolCallId":"a","success":false,"error":{"message":"timeout"}}});
    let report = read(
        vec![
            vec![ask.clone(), deny],
            vec![ask],
            vec![start("a"), generic],
        ],
        None,
    );
    let g = &report.groups[0];
    assert_eq!(g.counts.calls.calls, 1);
    let p = &g.tools[&Some("search".into())];
    assert_eq!((p.blocked.observed, p.blocked.unknown), (1, 1));
    assert_eq!((p.timeout.evaluated, p.timeout.unknown), (0, 1));
}

#[test]
fn decisions_are_scoped_and_neighboring_successes_do_not_resolve_a_failure() {
    let user = json!({"type":"user.message","data":{"content":"Relance"}});
    let mut different = start("b");
    different["data"]["arguments"]["query"] = "autre".into();
    let mut ambiguous = start("c");
    ambiguous["data"]["arguments"] = Value::Null;
    let report = read(
        vec![vec![
            user.clone(),
            start("a"),
            start("a"),
            failed("a", 120),
            different,
            ok("b"),
            ambiguous,
            ok("c"),
            user,
            start("d"),
            ok("d"),
        ]],
        None,
    );
    let g = &report.groups[0];
    assert_eq!((g.counts.calls.calls, g.counts.failures.calls), (4, 1));
    let p = &g.tools[&Some("search".into())];
    assert_eq!((p.timeout.observed, p.recovered.observed), (1, 0));
}

#[test]
fn tools_hooks_skills_and_agents_are_distinct_and_overlapping_loads_are_not_summed() {
    let load = json!({"type":"skill.invoked","data":{"name":"revue","trigger":"context-load","tokenCount":100}});
    let report = read(
        vec![vec![
            json!({"type":"session.skills_loaded","data":{"skills":[{"name":"revue"}]}}),
            load.clone(),
            load,
            json!({"type":"hook.start","data":{"hookInvocationId":"h","hookType":"revue"}}),
            json!({"type":"hook.end","data":{"hookInvocationId":"h","success":true,"durationMs":5}}),
            json!({"type":"subagent.started","data":{"agentName":"revue"}}),
            json!({"type":"tool.execution_start","data":{"toolCallId":"a","toolName":"revue"}}),
        ]],
        None,
    );
    assert_eq!(report.groups.len(), 4);
    let skill = &report.groups[0];
    assert_eq!(
        (skill.counts.available, skill.counts.loaded, skill.invoked),
        (1, 2, 0)
    );
    assert!(skill.potential.is_empty());
    assert_eq!(report.groups[1].counts.calls.millis, 5);
}

#[test]
fn a_replaced_source_never_supplies_stale_evidence() {
    let dir = Fixtures::new();
    let file = dir.0.join("events.jsonl");
    std::fs::write(
        &file,
        format!(
            "{}\n{}",
            json!({"type":"session.start","data":{"sessionId":"a"}}),
            start("x")
        ),
    )
    .unwrap();
    let lib = Sources::parse(["--copilot".into(), file.display().to_string()].into_iter())
        .unwrap()
        .load(Harness::Copilot);
    let root = &lib.sessions[0];
    let selected = Selected {
        harness: Harness::Copilot,
        session: 0,
        project: None,
        day: None,
        request: lib.extension_request(root, &root.id),
    };
    std::fs::write(file, "{}").unwrap();
    let report = Report::read([selected], &Default::default());
    assert_eq!(report.unreadable, 1);
    assert!(report.groups.is_empty());
}

#[test]
fn export_supplements_only_the_identified_call_and_flags_uncertain_overlap() {
    let mut span = json!({"type":"span","traceId":"t","spanId":"1","name":"execute_tool search","status":{"code":2},
        "attributes":{"gen_ai.conversation.id":"s0","gen_ai.tool.call.id":"a","mcp.server.name":"catalogue","mcp.tool.name":"search","gen_ai.tool.output_tokens":32,"error.type":"ETIMEDOUT"}});
    let log = vec![vec![start("a"), failed("a", 120)]];
    let report = read(log.clone(), Some(span.clone()));
    let failures = &report.groups[0].counts.failures;
    assert_eq!(
        (failures.calls, failures.tokens, failures.millis),
        (1, 32, 120)
    );
    span["attributes"]["gen_ai.tool.call.id"] = Value::Null;
    let report = read(log, Some(span));
    assert_eq!(report.partial, 1);
    let failures = &report.groups[0].counts.failures;
    assert_eq!((failures.calls, failures.priced), (1, 0));
}

#[test]
fn filtering_keeps_repeated_timeouts_in_one_session_and_never_rates_an_unfinished_call() {
    let report = read(
        vec![vec![
            start("a"),
            failed("a", 120),
            start("b"),
            failed("b", 180),
        ]],
        None,
    );
    let pattern = &report.groups[0].tools[&Some("search".into())].timeout;
    assert_eq!(
        (pattern.events, pattern.observed, pattern.evaluated),
        (2, 1, 1)
    );
    let report = read(vec![vec![start("d")]], None);
    let pattern = &report.groups[0].tools[&Some("search".into())].timeout;
    assert_eq!(
        (pattern.events, pattern.evaluated, pattern.unknown),
        (0, 0, 1)
    );
}
