use super::*;
use crate::imports::{
    Fixtures, Library, Sources,
    activity::optimization::{Report, Selected},
};
use serde_json::{Value, json};
use std::{
    io::Write,
    process::{Command, Stdio},
};

const START: u64 = 1_735_689_600_000_000_000;

fn at(second: u64) -> u64 {
    START + second * 1_000_000_000
}

fn session(dir: &Path, logs: Vec<Vec<(u64, Value)>>) -> (Library, Profile) {
    let mut args = Vec::new();
    for (i, log) in logs.into_iter().enumerate() {
        let path = dir.join(format!("thread-{i}.jsonl"));
        let lines = log
            .into_iter()
            .map(|(second, mut event)| {
                event["sessionId"] = "demo".into();
                event["cwd"] = "/demo/a".into();
                event["timestamp"] = format!("2025-01-01T00:00:{second:02}Z").into();
                if i != 0 {
                    event["isSidechain"] = true.into();
                    event["agentId"] = "child".into();
                }
                event.to_string()
            })
            .collect::<Vec<_>>()
            .join("\n");
        fs::write(&path, lines).unwrap();
        args.extend(["--claude".into(), path.display().to_string()]);
    }
    let lib = Sources::parse(args.into_iter())
        .unwrap()
        .load(Harness::Claude);
    let profile = Profile::new(
        Some(&dir.join("appearance.json")),
        Harness::Claude,
        &lib.sessions[0],
    )
    .unwrap();
    (lib, profile)
}

fn read(lib: &Library, profile: &Profile) -> Trace {
    lib.activity_request(&lib.sessions[0])
        .with_hooks(Some(profile.clone()))
        .read()
        .unwrap()
}

fn deposit(profile: &Profile, hook: Hook, data: &[(u64, &str)]) {
    profile.configure_at(hook, State::Active, START).unwrap();
    let mut lines = String::new();
    for &(s, id) in data {
        let mut r = json!({"at": at(s), "hook":hook});
        if !id.is_empty() {
            r["tool"] = id.into();
        }
        lines.push_str(&format!("{r}\n"));
    }
    fs::write(profile.dir.join(format!("{START}-demo.jsonl")), lines).unwrap();
}

fn call(id: &str, name: &str, args: Value) -> Value {
    json!({"type":"assistant","message":{"id":id,"content":[{"type":"tool_use","id":id,"name":name,"input":args}]}})
}

fn result(id: &str, failed: bool) -> Value {
    json!({"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":id,"is_error":failed,"content":"SECRET"}]}})
}

#[test]
fn two_failures_and_a_recovery_are_one_sequence_with_a_separate_local_verdict() {
    let dir = Fixtures::new();
    let mut log = vec![(1, json!({"type":"user","message":{"content":"SECRET"}}))];
    for (s, id) in [(2, "a"), (4, "b"), (6, "c")] {
        log.push((s, call(id, "Bash", json!({"command":"SECRET"}))));
        log.push((s + 1, result(id, id != "c")));
    }
    let (lib, profile) = session(&dir.0, vec![log]);
    assert!(read(&lib, &profile).corrections.total.is_none());
    assert!(!profile.dir.exists());
    deposit(
        &profile,
        Hook::PostToolUseFailure,
        &[(3, "a"), (3, "a"), (5, "b"), (41, "c")],
    );
    let trace = read(&lib, &profile);
    assert_eq!(trace.corrections.coverage[&START].count, 2);
    assert_eq!(trace.corrections.markers.len(), 1);
    let marker = &trace.corrections.markers[0];
    assert_eq!(
        marker
            .events
            .iter()
            .map(|&i| trace.events[i].position)
            .collect::<Vec<_>>(),
        [3, 5, 7]
    );
    assert_eq!(trace.corrections.total, None);
    profile.annotate(marker.key, Some(Choice::Confirm)).unwrap();
    profile
        .annotate(profile.manual_key(&trace.events[0]), Some(Choice::Manual))
        .unwrap();
    let review = read(&lib, &profile).corrections;
    assert_eq!(review.markers[0].choice, Some(Choice::Manual));
    assert_eq!(review.total, Some((1, 2)));
    profile.annotate(marker.key, Some(Choice::Dismiss)).unwrap();
    assert_eq!(read(&lib, &profile).corrections.total, Some((0, 2)));
    assert!(
        !fs::read_to_string(&profile.notes)
            .unwrap()
            .contains("SECRET")
    );
    assert!(
        !serde_json::to_string(&lib.sessions)
            .unwrap()
            .contains("Dismiss")
    );
    let report = Report::read(
        [Selected {
            harness: Harness::Claude,
            session: 0,
            project: profile.project.clone(),
            day: None,
            request: lib
                .extension_request(&lib.sessions[0], "demo")
                .with_hooks(Some(profile.clone())),
        }],
        &Default::default(),
    );
    assert_eq!(report.corrections.len(), 2);
    assert_eq!(report.corrections[1].choice, Some(Choice::Dismiss));
    assert_eq!(report.corrections[1].events.len(), 3);
    assert!(!format!("{report:?}").contains("SECRET"));
    let mut other = profile.clone();
    other.project = Some("/demo/b".into());
    assert!(read(&lib, &other).corrections.coverage.is_empty());
    other.session = "elsewhere".into();
    other.project.clone_from(&profile.project);
    assert!(read(&lib, &other).corrections.coverage.is_empty());
}

fn edit(s: u64, id: &str, before: &str, after: &str) -> [(u64, Value); 2] {
    let mut done = result(id, false);
    done["toolUseResult"] = json!({"filePath":"/demo/a/x","structuredPatch":[{
        "oldStart":1,"oldLines":1,"newStart":1,"newLines":1,
        "lines":[format!("-{before}"), format!("+{after}")]
    }]});
    [
        (s, call(id, "Edit", json!({"file_path":"/demo/a/x"}))),
        (s + 1, done),
    ]
}

#[test]
fn child_replacement_and_inverse_patch_lead_to_the_confirmed_edits() {
    let dir = Fixtures::new();
    let mut parent = edit(4, "b", "two", "three").to_vec();
    parent.extend(edit(7, "c", "three", "two"));
    parent.extend(edit(10, "d", "other", "four"));
    let (lib, profile) = session(&dir.0, vec![parent, edit(1, "a", "one", "two").to_vec()]);
    deposit(
        &profile,
        Hook::PostToolUse,
        &[(2, "a"), (5, "b"), (8, "c"), (11, "d")],
    );
    let trace = read(&lib, &profile);
    let markers = &trace.corrections.markers;
    assert_eq!(markers.len(), 3);
    assert!(markers[0].reason.contains("sous-agent"));
    assert_eq!(trace.events[markers[0].events[0]].agent, Some(0));
    assert!(markers[1].reason.contains("inverse"));
    assert!(markers[2].reason.contains("même fichier"));
    assert!(
        markers
            .iter()
            .flat_map(|m| &m.events)
            .all(|&i| trace.events[i].edit.is_some())
    );
}

#[test]
fn ambiguous_prompts_and_late_or_invalid_records_do_not_extend_coverage() {
    let dir = Fixtures::new();
    let prompt = json!({"type":"user","message":{"content":"SECRET"}});
    let (lib, profile) = session(
        &dir.0,
        vec![vec![
            (1, prompt.clone()),
            (2, prompt.clone()),
            (15, prompt.clone()),
            (27, prompt),
        ]],
    );
    deposit(
        &profile,
        Hook::UserPromptSubmit,
        &[(1, ""), (2, ""), (15, ""), (27, ""), (50, "")],
    );
    profile
        .configure_at(Hook::UserPromptSubmit, State::Paused, at(28))
        .unwrap();
    let mut file = fs::OpenOptions::new()
        .append(true)
        .open(profile.dir.join(format!("{START}-demo.jsonl")))
        .unwrap();
    writeln!(file, "invalid").unwrap();
    let review = read(&lib, &profile).corrections;
    assert_eq!(review.markers.len(), 1);
    assert_eq!(review.coverage[&START].count, 2);
    assert!(review.incomplete);
    assert_eq!(review.total, None);
}

#[test]
fn compaction_is_only_a_chronological_landmark() {
    let dir = Fixtures::new();
    let (lib, profile) = session(
        &dir.0,
        vec![vec![
            (1, json!({"type":"system","subtype":"compact_boundary"})),
            (2, call("a", "Bash", json!({"command":"SECRET"}))),
            (3, result("a", true)),
        ]],
    );
    deposit(&profile, Hook::PostToolUseFailure, &[(3, "a")]);
    let review = read(&lib, &profile).corrections;
    assert_eq!(review.markers.len(), 1);
    assert!(review.markers[0].reason.contains("causalité inconnue"));
}

pub(crate) fn invoke(dir: &Path, project: &str, hook: &str, id: &str) {
    let event = json!({"hook_event_name":hook,"session_id":"demo","cwd":project,
            "tool_use_id":id,"prompt":"SECRET","tool_input":{"command":"SECRET"},"tool_response":"SECRET"});
    invoke_native(dir, &[], event);
}

fn invoke_native(dir: &Path, args: &[&str], event: Value) {
    let start = std::time::Instant::now();
    let mut child = Command::new("python3")
        .args(["-IS", "scripts/claude-hook.py"])
        .args(args)
        .env("XDG_CONFIG_HOME", dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let _ = child
        .stdin
        .take()
        .unwrap()
        .write_all(event.to_string().as_bytes());
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success() && output.stdout.is_empty() && output.stderr.is_empty());
    eprintln!("Hook · {:?}", start.elapsed());
}

#[test]
fn adapter_is_local_scoped_silent_and_revocable() {
    let dir = Fixtures::new();
    let (lib, profile) = session(
        &dir.0,
        vec![vec![(
            1,
            json!({"type":"user","message":{"content":"SECRET"}}),
        )]],
    );
    assert!(
        Profile::new(
            Some(&dir.0.join("appearance.json")),
            Harness::Codex,
            &lib.sessions[0]
        )
        .unwrap()
        .project
        .is_none()
    );
    let run = |project: &str, hook: &str| invoke(&dir.0, project, hook, "a");
    assert_eq!(profile.project.as_deref(), Some("/demo/a"));
    let profile = Profile::new(
        Some(&dir.0.join("agent-replay/appearance.json")),
        Harness::Claude,
        &lib.sessions[0],
    )
    .unwrap();
    let file = profile.dir.join(format!("{START}-demo.jsonl"));
    run("/demo/a", "PostToolUse");
    assert!(!profile.dir.exists());
    profile
        .configure_at(Hook::PostToolUse, State::Active, START)
        .unwrap();
    run("/demo/b", "PostToolUse");
    run("/demo/a", "PostToolUseFailure");
    assert!(!file.exists());
    run("/demo/a", "PostToolUse");
    let data = fs::read_to_string(&file).unwrap();
    let r: Record = serde_json::from_str(&data).unwrap();
    assert_eq!(r.tool.as_deref(), Some("a"));
    assert!(!data.contains("SECRET"));
    profile.configure(Hook::PostToolUse, State::Paused).unwrap();
    run("/demo/a", "PostToolUse");
    assert_eq!(fs::read_to_string(&file).unwrap(), data);
    profile.configure(Hook::PostToolUse, State::Active).unwrap();
    run("/demo/a", "PostToolUse");
    let windows: Vec<Window> = load(&profile.config()).unwrap();
    let next = profile.dir.join(format!("{}-demo.jsonl", windows[1].start));
    let resumed = fs::read_to_string(&next).unwrap();
    profile.configure(Hook::PostToolUse, State::Off).unwrap();
    run("/demo/a", "PostToolUse");
    assert_eq!(fs::read_to_string(&next).unwrap(), resumed);
    assert_eq!(fs::read_to_string(&file).unwrap(), data);
}

pub(crate) fn native(dir: &Path, harness: Harness, log: Vec<(u64, Value)>) -> (Library, Profile) {
    let (flag, name, first) = match harness {
        Harness::Codex => (
            "--codex",
            "rollout-demo.jsonl",
            json!({
                "type":"session_meta","payload":{"id":"demo","source":"cli","cwd":"/demo/a"}
            }),
        ),
        Harness::Copilot => (
            "--copilot",
            "events.jsonl",
            json!({
                "type":"session.start","data":{"sessionId":"demo","context":{"gitRoot":"/demo/a","cwd":"/demo/a/src"}}
            }),
        ),
        _ => unreachable!(),
    };
    let path = dir.join(name);
    let lines = std::iter::once((0, first))
        .chain(log)
        .map(|(second, mut event)| {
            event["timestamp"] = format!("2025-01-01T00:00:{second:02}Z").into();
            event.to_string()
        })
        .collect::<Vec<_>>()
        .join("\n");
    fs::write(&path, lines).unwrap();
    let lib = Sources::parse([flag.into(), path.display().to_string()].into_iter())
        .unwrap()
        .load(harness);
    let profile = Profile::new(
        Some(&dir.join("agent-replay/appearance.json")),
        harness,
        &lib.sessions[0],
    )
    .unwrap();
    assert_eq!(profile.project.as_deref(), Some("/demo/a"));
    (lib, profile)
}

#[test]
fn codex_requires_a_logged_failure_and_matches_the_start_of_long_calls() {
    let dir = Fixtures::new();
    let mut log = vec![(
        1,
        json!({"type":"event_msg","payload":{"type":"user_message","message":"exemple"}}),
    )];
    for (begin, end, id, code) in [(2, 35, "a", 1), (36, 37, "b", 1), (38, 39, "c", 0)] {
        log.push((begin,json!({"type":"response_item","payload":{
            "type":"function_call","name":"exec_command","call_id":id,"arguments":r#"{"cmd":"SECRET"}"#
        }})));
        log.push((
            end,
            json!({"type":"event_msg","payload":{
                "type":"exec_command_end","call_id":id,"exit_code":code,"stderr":"SECRET"
            }}),
        ));
    }
    let (lib, profile) = native(&dir.0, Harness::Codex, log);
    assert!(
        profile
            .configure(Hook::PostToolUseFailure, State::Active)
            .is_err()
    );
    deposit(
        &profile,
        Hook::PreToolUse,
        &[(2, "a"), (36, "b"), (38, "c")],
    );
    let review = read(&lib, &profile).corrections;
    assert_eq!(review.coverage[&START].count, 3);
    assert_eq!(review.markers.len(), 1);
    assert!(review.markers[0].reason.contains("Échecs identiques"));
    assert_eq!(review.markers[0].events.len(), 3);
}

#[test]
fn codex_detects_only_confirmed_patches_and_requires_numbered_hunks_for_inversions() {
    let dir = Fixtures::new();
    let mut log = Vec::new();
    for (second, id, old, new) in [(1, "a", "one", "two"), (4, "b", "two", "one")] {
        log.push((second,json!({"type":"event_msg","payload":{
            "type":"patch_apply_end","call_id":id,"success":true,
            "changes":{"x":{"type":"update","unified_diff":format!("@@ -1 +1 @@\n-{old}\n+{new}\n")}}
        }})));
    }
    for (second, id, output) in [
        (6, "c", "Success. Updated the following files:\nM x"),
        (9, "d", "Failed"),
    ] {
        log.push((
            second,
            json!({"type":"response_item","payload":{
                "type":"custom_tool_call","call_id":id,"name":"apply_patch",
                "input":"*** Begin Patch\n*** Update File: x\n@@\n-one\n+two\n*** End Patch"
            }}),
        ));
        log.push((
            second + 1,
            json!({"type":"response_item","payload":{
                "type":"custom_tool_call_output","call_id":id,"output":output
            }}),
        ));
    }
    let (lib, profile) = native(&dir.0, Harness::Codex, log);
    deposit(
        &profile,
        Hook::PostToolUse,
        &[(1, "a"), (4, "b"), (7, "c"), (10, "d")],
    );
    let review = read(&lib, &profile).corrections;
    assert_eq!(review.markers.len(), 2);
    assert!(review.markers[0].reason.contains("inverse"));
    assert!(review.markers[1].reason.contains("même fichier"));
}

#[test]
fn copilot_without_call_ids_skips_ambiguous_and_duplicate_deposits() {
    let dir = Fixtures::new();
    let mut log = Vec::new();
    for (s, id) in [(1, "a"), (2, "b"), (6, "c"), (9, "d")] {
        log.push((
            s,
            json!({"type":"tool.execution_start","data":{
                "toolName":"bash","toolCallId":id,"arguments":{"command":"SECRET"}
            }}),
        ));
        log.push((
            s + 1,
            json!({"type":"tool.execution_complete","data":{
                "toolCallId":id,"success":false,"error":{"message":"SECRET"}
            }}),
        ));
    }
    let (lib, profile) = native(&dir.0, Harness::Copilot, log);
    assert!(profile.configure(Hook::PreToolUse, State::Active).is_err());
    deposit(
        &profile,
        Hook::PostToolUseFailure,
        &[(2, ""), (3, ""), (7, ""), (7, ""), (10, "")],
    );
    let review = read(&lib, &profile).corrections;
    assert_eq!(review.coverage[&START].count, 2);
    assert_eq!(review.markers.len(), 1);
    assert!(review.markers[0].reason.contains("Échecs identiques"));
    assert_eq!(review.total, None);
}

#[test]
fn copilot_links_the_embedded_agent_edit_to_the_parent() {
    let dir = Fixtures::new();
    let mut log = Vec::new();
    for (s, id, old, new) in [(1, "a", "one", "two"), (5, "b", "two", "three")] {
        let mut start =
            json!({"type":"tool.execution_start","data":{"toolName":"edit","toolCallId":id}});
        let mut end = json!({"type":"tool.execution_complete","data":{
            "toolCallId":id,"success":true,"fileEdits":[{"path":"x"}],
            "result":{"detailedContent":format!("diff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -1 +1 @@\n-{old}\n+{new}\n")}
        }});
        if id == "a" {
            start["agentId"] = "child".into();
            end["agentId"] = "child".into();
        }
        log.extend([(s, start), (s + 1, end)]);
    }
    let (lib, profile) = native(&dir.0, Harness::Copilot, log);
    deposit(&profile, Hook::PostToolUse, &[(2, ""), (6, "")]);
    let trace = read(&lib, &profile);
    assert_eq!(trace.corrections.markers.len(), 1);
    let marker = &trace.corrections.markers[0];
    assert!(marker.reason.contains("sous-agent"));
    assert_eq!(trace.events[marker.events[0]].agent, Some(0));
    assert_eq!(trace.events[marker.events[1]].agent, None);
}

#[test]
fn native_prompt_hooks_ignore_codex_message_copies_and_never_cross_profiles() {
    let dir = Fixtures::new();
    let mut log = Vec::new();
    for s in [1, 11] {
        log.push((s,json!({"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"SECRET"}]}})));
        log.push((
            s,
            json!({"type":"event_msg","payload":{"type":"user_message","message":"SECRET"}}),
        ));
    }
    let (codex, one) = native(&dir.0, Harness::Codex, log);
    let prompt = json!({"type":"user.message","data":{"content":"SECRET"}});
    let (copilot, two) = native(
        &dir.0,
        Harness::Copilot,
        vec![(1, prompt.clone()), (11, prompt)],
    );
    deposit(&one, Hook::UserPromptSubmit, &[(1, ""), (11, "")]);
    assert_eq!(read(&codex, &one).corrections.markers.len(), 1);
    assert!(read(&copilot, &two).corrections.coverage.is_empty());
    deposit(&two, Hook::UserPromptSubmit, &[(1, ""), (11, "")]);
    assert_eq!(read(&copilot, &two).corrections.markers.len(), 1);
}

#[test]
fn native_adapters_are_scoped_revocable_and_store_only_metadata() {
    let dir = Fixtures::new();
    let (_, codex) = native(&dir.0, Harness::Codex, vec![]);
    let (_, copilot) = native(&dir.0, Harness::Copilot, vec![]);
    let a = json!({"session_id":"demo","turn_id":"turn","cwd":"/demo/a","hook_event_name":"PreToolUse",
        "tool_use_id":"a","tool_input":{"cmd":"SECRET"}});
    let b = json!({"sessionId":"demo","cwd":"/demo/a","timestamp":now()/1_000_000,
        "toolName":"edit","toolArgs":"SECRET","toolResult":{"resultType":"success","textResultForLlm":"SECRET"}});
    for (profile, hook, args, event, id) in [
        (codex, Hook::PreToolUse, vec!["codex"], a, Some("a")),
        (
            copilot,
            Hook::PostToolUse,
            vec!["copilot", "postToolUse"],
            b,
            None,
        ),
    ] {
        let file = profile.dir.join(format!("{START}-demo.jsonl"));
        invoke_native(&dir.0, &args, event.clone());
        assert!(!file.exists());
        profile.configure_at(hook, State::Active, START).unwrap();
        let mut other = event.clone();
        other["cwd"] = "/demo/b".into();
        invoke_native(&dir.0, &args, other);
        assert!(!file.exists());
        invoke_native(&dir.0, &args, event.clone());
        let data = fs::read_to_string(&file).unwrap();
        let record: Record = serde_json::from_str(&data).unwrap();
        assert_eq!(record.hook, hook);
        assert_eq!(record.tool.as_deref(), id);
        assert!(!data.contains("SECRET"));
        profile.configure(hook, State::Off).unwrap();
        invoke_native(&dir.0, &args, event);
        assert_eq!(fs::read_to_string(file).unwrap(), data);
    }
}

#[test]
fn codex_exec_output_only_uses_the_native_exit_header() {
    let dir = Fixtures::new();
    let mut log = Vec::new();
    for (s, id, code) in [(1, "a", 1), (4, "b", 1), (7, "c", 0)] {
        log.push((s,json!({"type":"response_item","payload":{
            "type":"function_call","name":"exec_command","call_id":id,"arguments":r#"{"cmd":"SECRET"}"#
        }})));
        let output = format!(
            "Chunk ID: {id}\nWall time: 0.0001 seconds\nProcess exited with code {code}\nOriginal token count: 5\nOutput:\nProcess exited with code 1\nSECRET"
        );
        log.push((
            s + 1,
            json!({"type":"response_item","payload":{
                "type":"function_call_output","call_id":id,"output":output
            }}),
        ));
    }
    let (lib, profile) = native(&dir.0, Harness::Codex, log);
    deposit(&profile, Hook::PreToolUse, &[(1, "a"), (4, "b"), (7, "c")]);
    let review = read(&lib, &profile).corrections;
    assert_eq!(review.coverage[&START].count, 3);
    assert_eq!(review.markers.len(), 1);
    assert!(!format!("{review:?}").contains("SECRET"));
}
