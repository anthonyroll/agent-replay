use crate::imports::{Harness, Sources};

fn conversation(lines: Vec<serde_json::Value>) -> super::Trace {
    let dir = crate::imports::Fixtures::new();
    let path = dir.0.join("events.jsonl");
    let mut log = String::from(
        r#"{"type":"session.start","timestamp":"2026-12-10T12:00:00Z","data":{"sessionId":"histoire"}}"#,
    );
    for mut line in lines {
        line["timestamp"] = "2026-12-10T12:00:01Z".into();
        log.push('\n');
        log.push_str(&line.to_string());
    }
    std::fs::write(&path, log).unwrap();
    let lib = Sources::parse(["--copilot".into(), path.display().to_string()].into_iter())
        .unwrap()
        .load(Harness::Copilot);
    lib.activity_request(&lib.sessions[0]).read().unwrap()
}

#[test]
fn exchanges_keep_repeated_reads_and_intervening_actions_in_journal_order() {
    use serde_json::json;
    let mut log = vec![json!({"type":"user.message","data":{"content":"Vérifie le prix"}})];
    for (i, name) in std::iter::repeat_n("view", 30)
        .chain(["edit", "view"])
        .enumerate()
    {
        log.push(json!({"type":"tool.execution_start","data":{"toolCallId":i.to_string(),"toolName":name,"arguments":{"path":"prix.rs"}}}));
        log.push(json!({"type":"tool.execution_complete","data":{"toolCallId":i.to_string(),"success":true}}));
    }
    let tr = conversation(log);
    let groups = &tr.exchanges.groups;
    assert_eq!(
        groups.iter().map(|g| g.items.len()).collect::<Vec<_>>(),
        [1, 30, 1, 1]
    );
    assert_eq!(groups[1].request, Some(1));
    assert_eq!(groups[1].items[29], 60);
}

#[test]
fn exchanges_keep_the_model_change_on_an_intermediate_message() {
    use super::exchanges::Step;
    use serde_json::json;
    let tr = conversation(vec![
        json!({"type":"user.message","data":{"content":"Relis"}}),
        json!({"type":"assistant.usage","data":{"model":"a"}}),
        json!({"type":"assistant.message","data":{"phase":"commentary","content":"Je continue.","model":"b"}}),
    ]);
    assert_eq!(
        tr.exchanges
            .groups
            .iter()
            .map(|g| g.step)
            .collect::<Vec<_>>(),
        [Step::Request, Step::Model, Step::Message]
    );
}

#[test]
fn exchanges_do_not_promote_a_message_interrupted_by_an_error() {
    use super::exchanges::Step;
    use serde_json::json;
    let tr = conversation(vec![
        json!({"type":"user.message","data":{"content":"Relis"}}),
        json!({"type":"assistant.turn_start","data":{"turnId":"t"}}),
        json!({"type":"assistant.message","data":{"content":"Je continue."}}),
        json!({"type":"session.error","data":{"error":"Interruption"}}),
        json!({"type":"assistant.turn_end","data":{"turnId":"t"}}),
    ]);
    assert_eq!(tr.exchanges.groups[1].step, Step::Message);
}

#[test]
fn exchanges_keep_explicit_model_changes_and_split_on_missing_requests() {
    use super::exchanges::Step;
    use serde_json::json;
    let tr = conversation(vec![
        json!({"type":"user.message","data":{"content":"Première"}}),
        json!({"type":"session.model_change","data":{}}),
        json!({"type":"user.message","data":{}}),
        json!({"type":"tool.execution_start","data":{"toolCallId":"a","toolName":"view"}}),
    ]);
    assert_eq!(tr.exchanges.groups[1].step, Step::Model);
    assert_eq!(tr.exchanges.groups.last().unwrap().request, None);
    assert!(tr.exchanges.partial);
}

#[test]
fn exchanges_keep_a_late_failure_with_its_call_and_never_resolve_it_in_another_turn() {
    use super::exchanges::Step;
    use serde_json::json;
    let tr = conversation(vec![
        json!({"type":"user.message","data":{"content":"Première"}}),
        json!({"type":"tool.execution_start","data":{"toolCallId":"a","toolName":"view","arguments":{"path":"a.rs"}}}),
        json!({"type":"user.message","data":{"content":"Deuxième"}}),
        json!({"type":"tool.execution_complete","data":{"toolCallId":"a","success":false,"error":"absent"}}),
        json!({"type":"tool.execution_start","data":{"toolCallId":"b","toolName":"view","arguments":{"path":"a.rs"}}}),
        json!({"type":"tool.execution_complete","data":{"toolCallId":"b","success":true}}),
    ]);
    let groups = &tr.exchanges.groups;
    assert_eq!(
        groups
            .iter()
            .find(|g| g.step == Step::Failure)
            .unwrap()
            .request,
        Some(1)
    );
    assert!(!groups.iter().any(|g| g.step == Step::Recovery));
}

#[test]
fn exchanges_keep_the_source_order_across_simultaneous_threads() {
    use serde_json::json;
    let trace = conversation(vec![
        json!({"type":"session.error","agentId":"enfant","data":{"error":"Enfant"}}),
        json!({"type":"session.error","data":{"error":"Parent"}}),
    ]);
    assert_eq!(
        trace.events.iter().map(|e| e.agent).collect::<Vec<_>>(),
        [None, Some(0), None]
    );
}

#[test]
fn exchanges_require_a_final_signal_and_keep_only_confirmed_blockages() {
    use super::exchanges::Step;
    use serde_json::json;
    let trace = conversation(vec![
        json!({"type":"user.message","data":{"content":"Relis"}}),
        json!({"type":"assistant.turn_start","data":{"turnId":"t"}}),
        json!({"type":"permission.completed","data":{"result":"denied"}}),
        json!({"type":"permission.completed","data":{"result":"denied","blocked":true}}),
        json!({"type":"assistant.message","data":{"content":"En cours","phase":"commentary"}}),
        json!({"type":"assistant.turn_end","data":{"turnId":"t"}}),
        json!({"type":"assistant.message","data":{"content":"Sans tour"}}),
    ]);
    assert_eq!(
        trace
            .exchanges
            .groups
            .iter()
            .map(|g| g.step)
            .collect::<Vec<_>>(),
        [Step::Request, Step::Failure, Step::Message, Step::Message]
    );
    assert!(trace.exchanges.partial);
    assert_eq!(trace.exchanges.groups.last().unwrap().request, None);
}

#[test]
fn exchanges_keep_every_attempt_and_only_confirm_a_linked_recovery() {
    use super::exchanges::Step;
    use serde_json::json;
    let mut log = vec![json!({"type":"user.message","data":{"content":"Teste le filtre"}})];
    for i in 0..17 {
        let cmd = if i == 15 { "autre" } else { "filtre" };
        log.push(json!({"type":"tool.execution_start","data":{"toolCallId":i.to_string(),"toolName":"bash","arguments":{"command":cmd}}}));
        log.push(json!({"type":"tool.execution_complete","data":{"toolCallId":i.to_string(),"success":i>=15,"error":if i<15 {Some("absent")} else {None}}}));
    }
    let tr = conversation(log);
    let groups = &tr.exchanges.groups;
    assert_eq!(groups[1].step, Step::Failure);
    assert_eq!(groups[1].items.len(), 15);
    assert_eq!(groups[1].items[14], 31);
    assert_eq!(groups.last().unwrap().step, Step::Recovery);
    assert_eq!(groups.last().unwrap().items, [35]);
    assert_eq!(
        groups.iter().filter(|g| g.step == Step::Recovery).count(),
        1
    );
}

#[test]
fn context_observations_stop_at_compactions_and_model_changes_within_each_thread() {
    let library = Sources::parse(
        ["--copilot", "tests/fixtures/context/events.jsonl"]
            .map(String::from)
            .into_iter(),
    )
    .unwrap()
    .load(Harness::Copilot);
    let trace = library
        .activity_request(&library.sessions[0])
        .read()
        .unwrap();
    let tokens = |i| trace.reading(i).map(|(_, r)| r.tokens);
    assert_eq!(
        (tokens(0), tokens(2), tokens(3)),
        (None, Some(85000), Some(90000))
    );
    assert_eq!((tokens(4), tokens(5)), (None, None));
    assert_eq!((tokens(6), tokens(7)), (Some(0), None));
    let (_, incompatible) = trace.reading(8).unwrap();
    assert_eq!((incompatible.limit, incompatible.remainder()), (None, None));
    assert_eq!((tokens(9), tokens(10)), (Some(4), None));
}

#[test]
fn context_counts_only_confirmed_rereads_of_the_same_path_in_the_same_thread() {
    let dir = crate::imports::Fixtures::new();
    let path = dir.0.join("events.jsonl");
    std::fs::write(&path, r#"{"type":"session.start","timestamp":"2026-12-10T10:00:00Z","data":{"sessionId":"reads"}}
{"type":"tool.execution_start","timestamp":"2026-12-10T10:00:01Z","data":{"toolCallId":"a","toolName":"view","arguments":{"path":"a.rs"}}}
{"type":"tool.execution_complete","timestamp":"2026-12-10T10:00:02Z","data":{"toolCallId":"a","success":true}}
{"type":"session.compaction_complete","timestamp":"2026-12-10T10:00:03Z","data":{"success":true}}
{"type":"tool.execution_start","timestamp":"2026-12-10T10:00:04Z","data":{"toolCallId":"b","toolName":"view","arguments":{"path":"a.rs"}}}
{"type":"tool.execution_complete","timestamp":"2026-12-10T10:00:05Z","data":{"toolCallId":"b","success":false}}
{"type":"tool.execution_start","timestamp":"2026-12-10T10:00:06Z","data":{"toolCallId":"c","toolName":"view","arguments":{"path":"a.rs"}}}
{"type":"tool.execution_complete","timestamp":"2026-12-10T10:00:07Z","data":{"toolCallId":"c","success":true}}
{"type":"tool.execution_start","timestamp":"2026-12-10T10:00:08Z","agentId":"autre","data":{"toolCallId":"c","toolName":"view","arguments":{"path":"a.rs"}}}
{"type":"tool.execution_complete","timestamp":"2026-12-10T10:00:09Z","agentId":"autre","data":{"toolCallId":"c","success":true}}"#).unwrap();
    let library = Sources::parse(["--copilot".into(), path.display().to_string()].into_iter())
        .unwrap()
        .load(Harness::Copilot);
    let trace = library
        .activity_request(&library.sessions[0])
        .read()
        .unwrap();
    let pair = trace.history(None).unwrap().around(3).unwrap();
    assert_eq!(trace.details.rereads, Some(1));
    assert_eq!(trace.details.tools, Some(3 * super::SECOND));
    assert_eq!(pair.errors, [0, 1]);
    assert_eq!(pair.rereads, [0, 1]);
    assert_eq!(
        trace
            .events
            .iter()
            .filter(|e| e.label.contains("Relecture"))
            .count(),
        1
    );
}

#[test]
fn context_codex_preserves_evidence_without_counting_a_total_or_exposing_content() {
    use super::contributions::{Category, Volume};
    let dir = crate::imports::Fixtures::new();
    let path = dir.0.join("rollout-sample.jsonl");
    std::fs::write(&path, r#"{"type":"session_meta","timestamp":"2026-12-10T10:00:00Z","payload":{"id":"codex","model":"a"}}
{"type":"event_msg","timestamp":"2026-12-10T10:00:01Z","payload":{"type":"token_count","info":{"total_token_usage":{"total_tokens":5000},"model_context_window":20000}}}
{"type":"turn_context","timestamp":"2026-12-10T10:00:02Z","payload":{"model":"a","project_instructions":"TEST","user_instructions":"PRIVE"}}
{"type":"response_item","timestamp":"2026-12-10T10:00:03Z","payload":{"type":"message","role":"system","content":[{"type":"input_text","text":"PRIVE"}]}}
{"type":"event_msg","timestamp":"2026-12-10T10:00:04Z","payload":{"type":"token_count","info":{"context_tokens":12,"model_context_window":500}}}
{"type":"turn_context","timestamp":"2026-12-10T10:00:05Z","payload":{"model":"b"}}
{"type":"event_msg","timestamp":"2026-12-10T10:00:06Z","payload":{"type":"token_count","info":{"context_tokens":0}}}
{"type":"compacted","payload":{"message":"PRIVE"}}
{"type":"event_msg","timestamp":"2026-12-10T10:00:07Z","payload":{"type":"task_complete"}}"#).unwrap();
    let library = Sources::parse(["--codex".into(), path.display().to_string()].into_iter())
        .unwrap()
        .load(Harness::Codex);
    let trace = library
        .activity_request(&library.sessions[0])
        .read()
        .unwrap();
    assert!(trace.reading(1).is_none());
    assert!(trace.history(None).unwrap().initial.is_none());
    let (_, reading) = trace.reading(4).unwrap();
    assert_eq!(trace.details.peak_limit, Some(500));
    assert_eq!((reading.limit, reading.remainder()), (Some(500), Some(12)));
    let groups = trace.groups(4);
    let system = groups
        .iter()
        .find(|g| g.category == Category::System)
        .unwrap();
    assert_eq!(system.sources, [(3, Volume::Bytes(5))]);
    assert!(
        groups
            .iter()
            .any(|g| g.category == Category::Project && g.sources == [(2, Volume::Bytes(4))])
    );
    assert!(
        groups
            .iter()
            .any(|g| g.category == Category::User && g.sources == [(2, Volume::Bytes(5))])
    );
    assert!(trace.events.iter().all(|e| !e.label.contains("PRIVE")));
    assert!(trace.reading(5).is_none());
    assert!(trace.reading(7).is_none());
    assert!(trace.reading(8).is_none());
}

#[test]
fn context_counts_a_mirrored_tool_result_once() {
    use super::contributions::Category;
    let dir = crate::imports::Fixtures::new();
    let path = dir.0.join("rollout-mirror.jsonl");
    std::fs::write(&path, r#"{"type":"session_meta","timestamp":"2026-12-10T10:00:00Z","payload":{"id":"codex"}}
{"type":"event_msg","timestamp":"2026-12-10T10:00:01Z","payload":{"type":"exec_command_end","call_id":"c","output_tokens":500}}
{"type":"response_item","timestamp":"2026-12-10T10:00:02Z","payload":{"type":"function_call_output","call_id":"c","output_tokens":500}}
{"type":"event_msg","timestamp":"2026-12-10T10:00:03Z","payload":{"type":"task_complete"}}"#).unwrap();
    let library = Sources::parse(["--codex".into(), path.display().to_string()].into_iter())
        .unwrap()
        .load(Harness::Codex);
    let trace = library
        .activity_request(&library.sessions[0])
        .read()
        .unwrap();
    let groups = trace.groups(trace.events.len() - 1);
    let outputs = groups
        .iter()
        .find(|g| g.category == Category::Result)
        .unwrap();
    assert_eq!(outputs.observed, Some(500));
    assert_eq!(outputs.sources.len(), 1);
}

#[test]
fn session_clock_excludes_only_attested_breaks_and_counts_overlaps_once() {
    let library = Sources::parse(
        ["--copilot", "tests/fixtures/timeline/events.jsonl"]
            .map(String::from)
            .into_iter(),
    )
    .unwrap()
    .load(Harness::Copilot);
    let trace = library
        .activity_request(&library.sessions[0])
        .read()
        .unwrap();
    assert_eq!(trace.elapsed(), 3_645_000_000_000);
    assert_eq!(trace.active(), Some(225_000_000_000));
    assert_eq!(trace.details.waits, Some(720 * super::SECOND));
    assert_eq!(trace.details.tools, Some(25 * super::SECOND));
    assert_eq!(trace.details.first_edit, Some(3570 * super::SECOND));
    assert!(!trace.partial);
    assert_eq!(trace.breaks.len(), 2);
    assert_eq!(trace.events[0].stamp(), "2026-12-10 14:00:00");
}

#[test]
fn dated_edits_and_tools_from_each_harness_keep_their_coverage() {
    use super::Track;
    for (flag, path, harness, seconds) in [
        ("--claude", "tests/fixtures/claude", Harness::Claude, 3),
        (
            "--antigravity",
            "tests/fixtures/antigravity-cli",
            Harness::Antigravity,
            2,
        ),
    ] {
        let library = Sources::parse([flag, path].map(String::from).into_iter())
            .unwrap()
            .load(harness);
        let trace = library
            .activity_request(&library.sessions[0])
            .read()
            .unwrap();
        assert_eq!(trace.active(), Some(seconds * 1_000_000_000), "{flag}");
        assert!(trace.partial);
        assert!(
            trace
                .events
                .iter()
                .any(|e| e.track == Track::Edit && e.edit == Some(0))
        );
        assert!(trace.events.iter().any(|e| e.track == Track::Error));
        assert!(trace.events.iter().all(|e| !e.label.contains("PRIVE")));
    }
}

#[test]
fn adjacent_periods_keep_utc_boundaries_even_at_the_same_pixel() {
    let dir = crate::imports::Fixtures::new();
    let path = dir.0.join("rollout-clock.jsonl");
    std::fs::write(&path, r#"{"type":"session_meta","payload":{"id":"clock"}}
{"type":"event_msg","timestamp":"2026-12-10T10:00:00Z","payload":{"type":"task_started","turn_id":"a"}}
{"type":"event_msg","timestamp":"2026-12-10T10:00:05Z","payload":{"type":"approval_requested","id":"w"}}
{"type":"event_msg","timestamp":"2026-12-10T10:00:10Z","payload":{"type":"approval_resolved","id":"w"}}
{"type":"compacted","timestamp":"2026-12-10T10:00:10Z"}
{"type":"event_msg","timestamp":"2026-12-10T10:00:10Z","payload":{"type":"task_complete","turn_id":"a"}}
{"type":"event_msg","payload":{"type":"error"}}"#).unwrap();
    std::fs::write(dir.0.join("rollout-child.jsonl"), r#"{"type":"session_meta","payload":{"id":"aux","thread_source":"subagent","parent_thread_id":"clock"}}
{"type":"response_item","timestamp":"2026-12-10T10:00:05Z","payload":{"type":"function_call","call_id":"c","name":"test"}}
{"type":"response_item","timestamp":"2026-12-10T10:00:15Z","payload":{"type":"function_call_output","call_id":"c"}}"#).unwrap();
    let library =
        Sources::parse(["--codex".into(), dir.0.to_string_lossy().into_owned()].into_iter())
            .unwrap()
            .load(Harness::Codex);
    let request = || library.activity_request(&library.sessions[0]);
    let trace = request().read().unwrap();
    assert_eq!(trace.active(), Some(15_000_000_000));
    assert!(trace.breaks.is_empty());
    let bound = trace.first + 10_000_000_000;
    assert_eq!(trace.period(trace.first..bound).compactions, 0);
    assert_eq!(trace.period(bound..trace.last).compactions, 1);
    assert_eq!(trace.period(bound..trace.last).active, Some(5_000_000_000));
    assert!(
        trace
            .events
            .iter()
            .any(|e| e.at.is_none() && e.position == 7 && e.agent.is_none())
    );
    let stale = request();
    std::fs::write(&path, "{}").unwrap();
    assert!(stale.read().is_none());
}

#[test]
fn overlapping_calls_do_not_fill_unobserved_time() {
    let dir = crate::imports::Fixtures::new();
    let path = dir.0.join("events.jsonl");
    let log = include_str!("../../../tests/fixtures/timeline/events.jsonl");
    let input = log
        .lines()
        .take(6)
        .filter(|line| !line.contains("turn_start"))
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(&path, input).unwrap();
    let sources =
        Sources::parse(["--copilot".into(), path.to_string_lossy().into_owned()].into_iter())
            .unwrap();
    let library = sources.load(Harness::Copilot);
    let trace = library
        .activity_request(&library.sessions[0])
        .read()
        .unwrap();
    assert_eq!(trace.active(), Some(15_000_000_000));
    assert!(trace.partial);
    assert!(trace.breaks.is_empty());
}

#[test]
fn an_unresolved_wait_never_turns_elapsed_time_into_work() {
    let dir = crate::imports::Fixtures::new();
    let path = dir.0.join("events.jsonl");
    let log = include_str!("../../../tests/fixtures/timeline/events.jsonl");
    let input = log
        .lines()
        .take(12)
        .filter(|line| !line.contains("tool.") && !line.contains("permission.completed"))
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(&path, input).unwrap();
    let sources =
        Sources::parse(["--copilot".into(), path.to_string_lossy().into_owned()].into_iter())
            .unwrap();
    let library = sources.load(Harness::Copilot);
    let trace = library
        .activity_request(&library.sessions[0])
        .read()
        .unwrap();
    assert_eq!(trace.active(), None);
    assert_eq!(trace.details.waits, None);
    assert!(trace.partial);
    assert!(trace.breaks.is_empty());
}

#[test]
fn export_only_session_uses_its_own_dated_spans() {
    let dir = crate::imports::Fixtures::new();
    let path = dir.0.join("export.jsonl");
    std::fs::write(&path, r#"{"type":"span","traceId":"a","spanId":"1","name":"execute_tool view","startTime":[1796803200,0],"endTime":[1796803204,0],"attributes":{"gen_ai.conversation.id":"mine","gen_ai.tool.name":"view"}}
{"type":"span","traceId":"b","spanId":"2","name":"execute_tool test","startTime":[1796803200,0],"endTime":[1796803220,0],"attributes":{"gen_ai.conversation.id":"other"}}"#).unwrap();
    let library =
        Sources::parse(["--otel".into(), path.to_string_lossy().into_owned()].into_iter())
            .unwrap()
            .load(Harness::Copilot);
    let session = library.sessions.iter().find(|s| s.id == "mine").unwrap();
    let trace = library.activity_request(session).read().unwrap();
    assert_eq!(trace.active(), Some(4_000_000_000));
    assert_eq!(trace.elapsed(), 4_000_000_000);
}

#[test]
fn period_counts_one_compaction_for_a_start_and_its_confirmation() {
    let library = Sources::parse(
        ["--copilot", "tests/fixtures/statistics/events.jsonl"]
            .map(String::from)
            .into_iter(),
    )
    .unwrap()
    .load(Harness::Copilot);
    let trace = library
        .activity_request(&library.sessions[0])
        .read()
        .unwrap();
    assert_eq!(trace.period(trace.first..trace.last).compactions, 1);
}

#[test]
fn cli_marks_a_failed_test_as_an_error_and_keeps_its_duration() {
    let dir = crate::imports::Fixtures::new();
    let path = dir.0.join("exec.jsonl");
    std::fs::write(&path, r#"{"type":"thread.started","thread_id":"test"}
{"type":"item.started","timestamp":"2026-12-10T10:00:00Z","item":{"type":"command_execution","id":"check"}}
{"type":"item.completed","timestamp":"2026-12-10T10:00:10Z","item":{"type":"command_execution","id":"check","exit_code":1,"status":"failed"}}
{"type":"turn.completed","timestamp":"2026-12-10T10:00:11Z"}"#).unwrap();
    let library = Sources::parse(["--codex".into(), path.display().to_string()].into_iter())
        .unwrap()
        .load(Harness::Codex);
    let trace = library
        .activity_request(&library.sessions[0])
        .read()
        .unwrap();
    assert_eq!(trace.period(trace.first..trace.last).errors, 1);
    assert_eq!(trace.active(), Some(10_000_000_000));
    use super::{
        exchanges::Step,
        narrative::{ActionKind, FactKind},
    };
    let failure = trace
        .exchanges
        .groups
        .iter()
        .find(|g| g.step == Step::Failure)
        .unwrap()
        .items[0];
    let call = trace.exchanges.calls[&failure];
    assert!(matches!(
        trace.events[call].fact.as_ref().unwrap().kind,
        FactKind::Action {
            nature: ActionKind::Command,
            ..
        }
    ));
}
