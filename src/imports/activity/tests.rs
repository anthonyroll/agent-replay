use crate::imports::{Harness, Sources};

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
}
