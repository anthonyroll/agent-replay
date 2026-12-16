use super::*;
use crate::imports::{Harness, Sources};
use serde_json::{Value, json};

fn read(records: Vec<Value>) -> Option<Session> {
    let mut reader = Reader::default();
    for record in records {
        if !reader.push(&record, Default::default()) {
            break;
        }
    }
    reader.finish()
}

#[test]
fn codex_metrics_deduplicate_mirrors_and_keep_successive_compactions() {
    let s = read(vec![
        json!({"type":"session_meta","payload":{"id":"stats","model":"m1"}}),
        json!({"type":"event_msg","payload":{"type":"task_started","turn_id":"t1","model":"m1"}}),
        json!({"type":"turn_context","payload":{"turn_id":"t1","model":"m1"}}),
        json!({"type":"response_item","payload":{"type":"function_call","id":"c1","name":"exec_command"}}),
        json!({"type":"event_msg","payload":{"type":"item_completed","item":{"type":"CommandExecution","id":"c1","status":"failed"}}}),
        json!({"type":"event_msg","payload":{"type":"turn_failed","turn_id":"t1"}}),
        json!({"type":"event_msg","timestamp":"2026-12-14T10:00:00Z","payload":{"type":"item_completed","item":{"type":"ContextCompaction","id":"compact-1"}}}),
        json!({"type":"event_msg","timestamp":"2026-12-14T10:00:00Z","payload":{"type":"context_compacted","item_id":"compact-1"}}),
        json!({"type":"event_msg","timestamp":"2026-12-14T10:01:00Z","payload":{"type":"item_completed","item":{"type":"ContextCompaction","id":"compact-2"}}}),
        json!({"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":20,"output_tokens":7}}}}),
        json!({"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":20,"output_tokens":7}}}}),
    ]).unwrap();
    assert_eq!(s.stats.turns.value, Some(1));
    assert_eq!(s.stats.calls.value, Some(1));
    assert_eq!(s.stats.errors.value, Some(2)); // Un échec d’outil et un échec de tour.
    assert_eq!(s.stats.input.value, Some(20));
    assert_eq!(s.stats.output.value, Some(7));
    assert_eq!(s.stats.compactions.len(), 2);
    assert_eq!(s.stats.compactions[0].position, 7);
    assert_eq!(s.stats.compactions[0].model.as_deref(), Some("m1"));
    assert_eq!(s.stats.compactions[1].position, 9);
}

fn meta(id: &str) -> Value {
    json!({"type":"session_meta","payload":{"id":id,"source":"cli","originator":"codex_cli_rs"}})
}

#[test]
fn cli_counts_repeated_calls_and_sums_only_per_turn_usage() {
    let s = read(vec![
        json!({"type":"thread.started","thread_id":"a"}),
        json!({"type":"turn.started"}),
        json!({"type":"item.started","item":{"type":"command_execution","id":"a"}}),
        json!({"type":"item.completed","item":{"type":"command_execution","id":"a","exit_code":1}}),
        json!({"type":"turn.completed","usage":{"input_tokens":10,"output_tokens":3}}),
        json!({"type":"turn.started"}),
        json!({"type":"item.completed","item":{"type":"command_execution","id":"b","exit_code":0}}),
        json!({"type":"turn.completed","usage":{"input_tokens":30,"output_tokens":7}}),
    ])
    .unwrap();
    assert_eq!(s.stats.calls.value, Some(2));
    assert_eq!(s.stats.errors.value, Some(1));
    assert_eq!(s.stats.turns.value, Some(2));
    assert_eq!(s.stats.input.value, Some(40));
    assert_eq!(s.stats.output.value, Some(10));
}

fn sources(paths: &[&str]) -> Sources {
    Sources::parse(paths.iter().map(|x| x.to_string())).unwrap()
}

#[test]
fn desktop_owns_its_agents_but_not_their_edits() {
    let options = sources(&[
        "--codex",
        "tests/fixtures/codex",
        "--codex",
        "tests/fixtures/codex/sessions",
    ]);
    assert_eq!(options.initial(), Some(Harness::Codex));
    assert!(options.clone().load(Harness::Copilot).sessions.is_empty());
    let library = options.load(Harness::Codex);
    assert!(library.warnings.is_empty());
    assert_eq!(library.sessions.len(), 2);
    let root = &library.sessions[0];
    assert_eq!(root.origin, Origin::Desktop);
    assert_eq!(root.id, "demo-panier");
    assert_eq!(root.changes.len(), 1);
    assert!(root.tools.available.contains("search_docs"));
    assert!(root.mcp.invoked.contains("projet/lire"));
    assert!(root.tools.invoked.contains("collaboration.spawn_agent"));
    assert_eq!(root.agents.len(), 2);
    let child = root
        .agents
        .iter()
        .find(|a| a.agent_name.as_deref() == Some("Calcul"))
        .unwrap();
    assert!(child.models.contains("gpt-5.4-mini"));
    assert!(!root.models.contains("gpt-5.4-mini"));
    assert!(child.mcp.invoked.is_empty());
    assert_eq!(child.changes.len(), 2);
    assert!(
        child.changes[1]
            .diff
            .as_deref()
            .unwrap()
            .contains("+#[test]")
    );
    let cli = &library.sessions[1];
    assert_eq!(cli.origin, Origin::Cli);
    assert_eq!(cli.changes[0].label, "commande.rs");
    assert!(
        cli.changes[0]
            .diff
            .as_deref()
            .unwrap()
            .contains("+    stock > 0")
    );
    assert!(cli.agents.is_empty());
}

#[test]
fn explicit_cli_stream_has_paths_but_no_fabricated_diff() {
    let library = sources(&["--codex", "tests/fixtures/codex/exec.jsonl"]).load(Harness::Codex);
    assert_eq!(library.sessions.len(), 1);
    let cli = &library.sessions[0];
    assert_eq!(cli.source(), "Codex CLI");
    assert!(cli.tools.invoked.contains("exec_command"));
    assert_eq!(cli.changes.len(), 1);
    assert!(cli.changes[0].diff.is_none());
}

#[test]
fn activity_tracks_latest_record_timestamp_without_changing_meta_start() {
    let session = read(vec![
        json!({"type":"session_meta","payload":{"id":"dated","source":"cli","timestamp":"2026-12-10T09:00:00Z"}}),
        json!({"type":"event_msg","timestamp":"2026-12-10T10:05:00+01:00","payload":{"type":"unknown"}}),
        json!({"type":"response_item","timestamp":"2026-12-10T08:30:00Z","payload":{"type":"message"}}),
    ]).unwrap();
    assert_eq!(session.started_at, "2026-12-10T09:00:00Z");
    assert_eq!(session.activity_at(), "2026-12-10T09:05:00.000000000Z");
}

#[test]
fn sources_do_not_leak_into_each_other() {
    let inputs = sources(&[
        "--copilot",
        "tests/fixtures/copilot",
        "--codex",
        "tests/fixtures/codex/exec.jsonl",
    ]);
    assert_eq!(
        inputs.clone().load(Harness::Codex).sessions[0].id,
        "demo-exec"
    );
    assert_eq!(
        inputs.load(Harness::Copilot).sessions[0].id,
        "exemple-facturation"
    );
    assert!(
        sources(&["--copilot", "tests/fixtures/copilot"])
            .load(Harness::Codex)
            .sessions
            .is_empty()
    );
    assert!(Sources::parse(["--codex".to_owned()].into_iter()).is_err());
    let invalid = sources(&[
        "--codex",
        "missing.jsonl",
        "--codex",
        "tests/fixtures/codex/exec.jsonl",
    ])
    .load(Harness::Codex);
    assert_eq!(invalid.warnings.len(), 1);
    assert_eq!(invalid.sessions.len(), 1);
}

#[test]
fn skips_guardian_threads_and_ambiguous_identifiers() {
    assert!(read(vec![json!({"type":"turn_context","payload":{"model":"a"}})]).is_none());
    assert!(read(vec![meta("one"), meta("two")]).is_none());
    for attrs in [
        json!({"id":"g","thread_source":"guardian_review"}),
        json!({"id":"g","source":{"subagent":{"other":"guardian"}}}),
    ] {
        assert!(read(vec![json!({"type":"session_meta","payload":attrs})]).is_none());
    }
    let unknown = read(vec![
        json!({"type":"session_meta","payload":{"id":"a","source":"vscode"}}),
    ])
    .unwrap();
    assert_eq!(unknown.origin, Origin::Codex);
}

#[test]
fn shared_desktop_and_cli_id_leaves_the_agent_unattached() {
    let root = |origin| Session {
        id: "shared".into(),
        origin,
        ..Session::default()
    };
    let child = Session {
        id: "child".into(),
        origin: Origin::Agent,
        parent_id: Some("shared".into()),
        started_at: "2026-12-10T11:00:00Z".into(),
        ..Session::default()
    };
    let mut library = Library::collect(
        [root(Origin::Desktop), root(Origin::Cli), child],
        Vec::new(),
    );
    group_agents(&mut library);

    assert_eq!(library.sessions.len(), 3);
    assert_eq!(library.sessions[0].id, "child");
    assert!(library.sessions.iter().all(|s| s.agents.is_empty()));
    assert!(
        library.sessions[1..]
            .iter()
            .all(|s| s.activity_at().is_empty())
    );
    assert_eq!(library.latest_index(), None);
}

#[test]
fn links_nested_agents_by_ids_only_and_handles_cycles() {
    let child = |id: &str, parent: &str| {
        read(vec![json!({"type":"session_meta","payload":{
            "id":id,"source":{"subagent":{"thread_spawn":{"parent_thread_id":parent}}}
        }})])
        .unwrap()
    };
    let mut library = Library::collect(
        [
            read(vec![meta("root")]).unwrap(),
            child("a", "root"),
            child("b", "a"),
            child("missing", "elsewhere"),
            child("orphan", "missing"),
            child("c", "d"),
            child("d", "c"),
            child("descendant", "c"),
            child("self", "self"),
        ],
        Vec::new(),
    );
    group_agents(&mut library);
    let root = library.sessions.iter().find(|s| s.id == "root").unwrap();
    assert_eq!(root.agents.len(), 2);
    assert!(root.agents.iter().all(|s| s.id == "a" || s.id == "b"));
    let unrelated: Vec<_> = library
        .sessions
        .iter()
        .filter(|s| s.origin == Origin::Agent)
        .collect();
    let missing = unrelated.iter().find(|s| s.id == "missing").unwrap();
    assert_eq!(missing.agents.len(), 1);
    assert_eq!(missing.agents[0].id, "orphan");
    assert!(
        unrelated
            .iter()
            .filter(|s| s.id != "missing")
            .all(|s| s.agents.is_empty())
    );
    assert_eq!(
        unrelated.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
        ["c", "d", "descendant", "missing", "self"]
    );
}

#[test]
fn dated_agent_activity_updates_parent_without_becoming_a_root_choice() {
    let root = read(vec![json!({"type":"session_meta","payload":{
        "id":"root","timestamp":"2026-12-10T09:00:00Z","source":"vscode"
    }})])
    .unwrap();
    let other = read(vec![json!({"type":"session_meta","payload":{
        "id":"other","timestamp":"2026-12-10T10:00:00Z","source":"vscode"
    }})])
    .unwrap();
    let agent = read(vec![json!({"type":"session_meta","payload":{
        "id":"child","timestamp":"2026-12-10T11:00:00Z",
        "source":{"subagent":{"thread_spawn":{"parent_thread_id":"root"}}}
    }})])
    .unwrap();
    let mut library = Library::collect([root, other, agent], Vec::new());
    group_agents(&mut library);
    assert_eq!(library.sessions[0].id, "root");
    assert_eq!(library.sessions[0].started_at, "2026-12-10T09:00:00Z");
    assert_eq!(
        library.sessions[0].activity_at(),
        "2026-12-10T11:00:00.000000000Z"
    );
    assert_eq!(library.sessions[0].agents[0].origin, Origin::Agent);
    assert_eq!(library.latest_index(), Some(0));
}

#[test]
fn only_successful_changes_count_and_duplicate_ids_are_ignored() {
    let change = |id: &str, status: &str| {
        json!({"type":"event_msg","payload":{
            "type":"item_completed","item":{"type":"FileChange","id":id,"status":status,
            "changes":{"a.rs":{"type":"add","content":"new\n"}}}
        }})
    };
    let s = read(vec![meta("a"),change("f","failed"),change("d","declined"),
        change("ok","completed"),change("ok","completed"),
        json!({"type":"event_msg","payload":{"type":"patch_apply_end","call_id":"ok","success":true,"changes":{"b":{"type":"delete","content":"x"}}}}),
        json!({"type":"item.started","item":{"type":"file_change","status":"completed","changes":[{"path":"not.rs"}]}})
    ]).unwrap();
    assert_eq!(s.changes.len(), 1);
    assert_eq!(s.changes[0].label, "a.rs");
}

#[test]
fn renames_deletions_missing_hunks_and_partial_edits() {
    let change = changes::file_change(&json!({
        "C:\\private\\old.rs":{"type":"update","move_path":"/tmp/new.rs","unified_diff":"@@ -1 +1 @@\n-old\n+new\n"},
        "secrets/deleted.rs":{"type":"delete","content":"removed"},
        "missing.rs":{"type":"update","unified_diff":"@@ -1 +1 @@\n-incomplete"}
    })).unwrap();
    let diff = change.diff.unwrap();
    assert!(change.partial);
    assert!(change.label.contains("old.rs → new.rs"));
    assert!(diff.contains("--- a/old.rs\n+++ b/new.rs\n"));
    assert!(diff.contains("+++ /dev/null\n@@ -1,1 +0,0 @@\n-removed\n\\ No newline"));
    assert!(!diff.contains("incomplete") && !diff.contains("private") && !diff.contains("secrets"));
}

#[test]
fn cli_patch_requires_a_matching_positive_result() {
    assert!(changes::confirmed(&json!(
        "Exit code: 0\nWall time: 0 seconds\nOutput:\nSuccess. Updated the following files:\nM abc.rs"
    )));
    assert!(!changes::confirmed(&json!(
        "Exit code: 1\nOutput:\nSuccess. Updated the following files:"
    )));
    let call = |id: &str| {
        json!({"type":"response_item","payload":{"type":"custom_tool_call",
        "name":"apply_patch","call_id":id,"input":"*** Begin Patch\n*** Update File: src/abc.rs\n@@\n-old\n+new\n*** End Patch"}})
    };
    let result = |id: &str, output: &str| json!({"type":"response_item","payload":{"type":"custom_tool_call_output","call_id":id,"output":output}});
    let ok = "Success. Updated the following files:\nM src/abc.rs\nprivate output";
    let s = read(vec![
        meta("a"),
        call("failed"),
        result("failed", "Error"),
        call("pending"),
        result("unknown", ok),
        call("succeeded"),
        result("succeeded", ok),
    ])
    .unwrap();
    assert_eq!(s.changes.len(), 1);
    let diff = s.changes[0].diff.as_deref().unwrap();
    assert!(diff.contains("-old\n+new"));
    assert!(!diff.contains("private output"));
}

#[test]
fn excludes_messages_arguments_and_tool_outputs() {
    let s=read(vec![meta("a"),
        json!({"type":"response_item","payload":{"type":"message","content":"private prompt"}}),
        json!({"type":"response_item","payload":{"type":"function_call","name":"mcp__repo__read","arguments":"private arguments"}}),
        json!({"type":"response_item","payload":{"type":"function_call_output","output":"private output"}}),
        json!({"type":"event_msg","payload":{"type":"item_completed","item":{"type":"McpToolCall","server":"docs","tool":"read","result":"private response"}}})
    ]).unwrap();
    assert_eq!(s.mcp.invoked.len(), 2);
    assert!(s.mcp.invoked.contains("repo/read"));
    assert!(!format!("{s:?}").contains("private"));
    assert!(s.changes.is_empty());
}

#[test]
fn ratios_use_completed_calls_and_compatible_cache() {
    let s = read(vec![
        json!({"type":"thread.started","thread_id":"ratio"}),
        json!({"type":"item.completed","item":{"type":"command_execution","id":"a","exit_code":1}}),
        json!({"type":"item.completed","item":{"type":"command_execution","id":"a","exit_code":1}}),
        json!({"type":"item.completed","item":{"type":"command_execution","id":"b","exit_code":0}}),
        json!({"type":"turn.completed","usage":{"input_tokens":1000,"cached_input_tokens":400,"output_tokens":100}}),
    ]).unwrap();
    assert_eq!(s.stats.failure_ratio(), Some((1, 2)));
    assert_eq!(s.stats.cache_ratio(), Some((400, 1000)));
}

#[test]
fn ratios_reject_unknown_zero_and_inconsistent_bases() {
    let read_usage = |usage: Value| {
        read(vec![
            json!({"type":"thread.started","thread_id":"ratio"}),
            json!({"type":"turn.completed","usage":usage}),
        ])
        .unwrap()
    };
    assert_eq!(
        read_usage(json!({"input_tokens":0,"cached_input_tokens":0}))
            .stats
            .cache_ratio(),
        None
    );
    assert_eq!(
        read_usage(json!({"input_tokens":10})).stats.cache_ratio(),
        None
    );
    assert_eq!(
        read_usage(json!({"input_tokens":10,"cached_input_tokens":11}))
            .stats
            .cache_ratio(),
        None
    );
    let s = read(vec![meta("unknown"), json!({"type":"response_item","payload":{"type":"function_call","call_id":"a","name":"tool"}})]).unwrap();
    assert_eq!(s.stats.failure_ratio(), None);
    let s = read(vec![meta("total"), json!({"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":1000,"cached_input_tokens":400,"output_tokens":100}}}}), json!({"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":1000,"cached_input_tokens":400,"output_tokens":100}}}})]).unwrap();
    assert_eq!(s.stats.cache_ratio(), Some((400, 1000)));
    let s = read(vec![
        meta("incoherent"),
        json!({"type":"turn.completed","usage":{"input_tokens":10,"cached_input_tokens":11}}),
        json!({"type":"turn.completed","usage":{"input_tokens":900,"cached_input_tokens":0}}),
    ])
    .unwrap();
    assert_eq!(s.stats.cache_ratio(), None);
}
