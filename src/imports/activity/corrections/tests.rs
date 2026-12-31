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
    let start = std::time::Instant::now();
    let mut child = Command::new("python3")
        .args(["-IS", "scripts/claude-hook.py"])
        .env("XDG_CONFIG_HOME", dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let event = json!({"hook_event_name":hook,"session_id":"demo","cwd":project,
            "tool_use_id":id,"prompt":"SECRET","tool_input":{"command":"SECRET"},"tool_response":"SECRET"});
    let _ = child
        .stdin
        .take()
        .unwrap()
        .write_all(event.to_string().as_bytes());
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success() && output.stdout.is_empty() && output.stderr.is_empty());
    eprintln!("Hook {hook} · {:?}", start.elapsed());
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
