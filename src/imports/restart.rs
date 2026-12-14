use super::{Harness, Library, Session, Sources};
use crate::ui::measurement;
use std::{env, fs, path::PathBuf, process::Command};

struct Fixtures(PathBuf);

impl Fixtures {
    fn new() -> Self {
        let name = std::thread::current().name().unwrap().to_owned();
        let dir = env::temp_dir().join(format!("agent-replay-{}-{name}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for Fixtures {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn restart_restores_both_libraries_without_reading_journals() {
    if let Ok(phase) = env::var("AGENT_REPLAY_TEST_PHASE") {
        let sources = Sources::parse(
            [
                "--copilot",
                "tests/fixtures/copilot",
                "--otel",
                "tests/fixtures/copilot/otel.jsonl",
                "--codex",
                "tests/fixtures/codex",
                "--codex",
                "tests/fixtures/statistics",
            ]
            .into_iter()
            .map(String::from),
        )
        .unwrap();
        let copilot = sources.clone().open(Harness::Copilot);
        let codex = sources.clone().open(Harness::Codex);
        assert_eq!(copilot.sessions.len(), 2);
        let merged = &copilot.sessions[copilot.latest_index().unwrap()];
        assert!(merged.native && merged.otel);
        assert_eq!(merged.changes.len(), 2);
        assert!(copilot.warnings.is_empty() && codex.warnings.is_empty());
        let parent = codex
            .sessions
            .iter()
            .find(|s| s.id == "demo-panier")
            .unwrap();
        assert_eq!(parent.agents.len(), 2);
        assert_eq!(parent.changes.len(), 1);
        assert_eq!(codex.sessions[0].stats.duration.value, Some(40_000));
        if phase == "cold" {
            assert!(measurement::bytes() > 0);
        } else {
            assert_eq!(measurement::bytes(), 0);
        }
        for (harness, opened) in [(Harness::Copilot, copilot), (Harness::Codex, codex)] {
            let reference = sources.clone().load(harness);
            assert_eq!(opened.latest_index(), reference.latest_index());
            assert_eq!(opened.warnings, reference.warnings);
            compare_threads(&opened, &opened.sessions, &reference.sessions);
        }
        return;
    }
    let dir = Fixtures::new();
    for phase in ["cold", "warm"] {
        let status = Command::new(env::current_exe().unwrap())
            .args(["--exact", std::thread::current().name().unwrap()])
            .env("XDG_CACHE_HOME", &dir.0)
            .env("AGENT_REPLAY_TEST_PHASE", phase)
            .status()
            .unwrap();
        assert!(status.success(), "{phase}");
    }
}

fn compare_threads(library: &Library, actual: &[Session], expected: &[Session]) {
    assert_eq!(actual.len(), expected.len());
    for (a, b) in actual.iter().zip(expected) {
        assert_eq!(
            (&a.id, a.origin, &a.started_at),
            (&b.id, b.origin, &b.started_at)
        );
        assert_eq!(a.activity_at(), b.activity_at());
        assert_eq!(a.stats.measures(), b.stats.measures());
        assert_eq!(a.changes.len(), b.changes.len());
        for (change, reference) in a.changes.iter().zip(&b.changes) {
            assert_eq!(change.label, reference.label);
            assert_eq!(change.context, reference.context);
            assert_eq!(change.partial, reference.partial);
            let request = library.diff_request(change);
            assert_eq!(request.is_some(), reference.diff.is_some());
            assert_eq!(request.and_then(|r| r.read()), reference.diff);
        }
        compare_threads(library, &a.agents, &b.agents);
    }
}

#[test]
fn reverse_order_keeps_the_partial_diff_and_context_of_each_edit() {
    let dir = Fixtures::new();
    let journal = dir.0.join("rollout-edits.jsonl");
    fs::write(&journal, concat!(
        "\u{feff}{\"type\":\"thread.started\",\"thread_id\":\"edits\"}\r\n",
        "invalid record\n\n",
        r#"{"type":"item.completed","item":{"type":"file_change","id":"a","status":"completed","changes":[{"path":"file.rs","type":"add","content":"first"}]}}"#, "\n",
        r#"{"type":"item.completed","item":{"type":"file_change","id":"b","status":"completed","changes":[{"path":"file.rs","type":"delete","content":"second"},{"path":"missing.rs"}]}}"#,
    )).unwrap();
    let sources =
        Sources::parse(["--codex".to_owned(), journal.to_str().unwrap().into()].into_iter())
            .unwrap();
    let reference = sources.clone().load(Harness::Codex);
    let expected = &reference.sessions[0].changes;
    assert!(expected[1].partial && !expected[0].partial);
    for _ in 0..2 {
        let library = sources.clone().open_in(Harness::Codex, Some(&dir.0));
        assert_eq!(library.warnings, reference.warnings);
        assert_eq!(library.warnings.len(), 1);
        for i in [1, 0] {
            let change = &library.sessions[0].changes[i];
            assert!(change.diff.is_none());
            assert_eq!(change.context, expected[i].context);
            assert_eq!(change.partial, expected[i].partial);
            assert_eq!(
                library.diff_request(change).unwrap().read(),
                expected[i].diff
            );
        }
    }
}

#[test]
fn explicit_file_after_discovery_restricts_both_libraries() {
    if let Some(mode) = env::var_os("AGENT_REPLAY_TEST_SCOPE") {
        let broad = mode == "discovery";
        let sources = if broad {
            Sources::default()
        } else {
            let file = PathBuf::from(env::var_os("CODEX_HOME").unwrap())
                .join("archived_sessions/rollout-cli.jsonl");
            Sources::parse(["--codex".into(), file.to_str().unwrap().into()].into_iter()).unwrap()
        };
        let copilot = sources.clone().open(Harness::Copilot);
        let codex = sources.open(Harness::Codex);
        if broad {
            assert_eq!(copilot.sessions.len(), 1);
            assert_eq!(codex.sessions.len(), 2);
        } else {
            assert!(copilot.sessions.is_empty());
            assert_eq!(codex.sessions.len(), 1);
            assert_eq!(codex.sessions[0].origin, super::Origin::Cli);
        }
        return;
    }
    // Isoler aussi le répertoire courant pour désactiver la découverte du profil Windows.
    let dir = Fixtures::new();
    fs::create_dir(dir.0.join("session-state")).unwrap();
    fs::copy(
        "tests/fixtures/copilot/events.jsonl",
        dir.0.join("session-state/events.jsonl"),
    )
    .unwrap();
    for mode in ["discovery", "single"] {
        let status = Command::new(env::current_exe().unwrap())
            .args(["--exact", std::thread::current().name().unwrap()])
            .current_dir(&dir.0)
            .env("XDG_CACHE_HOME", &dir.0)
            .env(
                "CODEX_HOME",
                fs::canonicalize("tests/fixtures/codex").unwrap(),
            )
            .env("COPILOT_HOME", &dir.0)
            .env_remove("COPILOT_OTEL_FILE_EXPORTER_PATH")
            .env("AGENT_REPLAY_TEST_SCOPE", mode)
            .status()
            .unwrap();
        assert!(status.success(), "{mode}");
    }
}

#[test]
fn an_explicit_journal_is_read_only_even_at_the_index_path() {
    let dir = Fixtures::new();
    Sources::parse(
        ["--copilot", "tests/fixtures/copilot"]
            .into_iter()
            .map(String::from),
    )
    .unwrap()
    .open_in(Harness::Copilot, Some(&dir.0));
    let path = fs::read_dir(&dir.0)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let fixture = include_bytes!("../../tests/fixtures/copilot/events.jsonl");
    fs::write(&path, fixture).unwrap();
    let library = Sources::parse(["--copilot".into(), path.to_str().unwrap().into()].into_iter())
        .unwrap()
        .open_in(Harness::Copilot, Some(&dir.0));
    assert_eq!(library.sessions.len(), 1);
    assert!(fs::read(&path).unwrap() == fixture);
    // L’autre bibliothèque peut avoir reçu ce même chemin explicitement.
    let sources = Sources::parse(
        [
            "--codex",
            path.to_str().unwrap(),
            "--copilot",
            "tests/fixtures/copilot",
        ]
        .into_iter()
        .map(String::from),
    )
    .unwrap();
    sources.open_in(Harness::Copilot, Some(&dir.0));
    assert!(fs::read(&path).unwrap() == fixture);
}

#[test]
fn a_replaced_or_deleted_journal_cannot_supply_a_different_edit() {
    let dir = Fixtures::new();
    let path = dir.0.join("events.jsonl");
    let initial = include_str!("../../tests/fixtures/copilot/events.jsonl");
    fs::write(&path, initial).unwrap();
    let sources =
        Sources::parse(["--copilot".into(), path.to_str().unwrap().into()].into_iter()).unwrap();
    let open = || sources.clone().open_in(Harness::Copilot, Some(&dir.0));
    let library = open();
    let request = library
        .diff_request(&library.sessions[0].changes[0])
        .unwrap();
    let replacement = dir.0.join("replacement");
    fs::write(
        &replacement,
        initial.replace("prix * quantite", "prix + quantite"),
    )
    .unwrap();
    fs::rename(replacement, &path).unwrap();
    assert!(request.read().is_none());
    let updated = open();
    let request = || {
        updated
            .diff_request(&updated.sessions[0].changes[0])
            .unwrap()
    };
    assert!(request().read().unwrap().contains("prix + quantite"));
    fs::remove_file(path).unwrap();
    assert!(request().read().is_none());
    assert!(open().sessions.is_empty());
}

#[test]
fn cache_artifacts_exclude_private_content_and_confirmed_proposals_can_be_reread() {
    let dir = Fixtures::new();
    let cache = dir.0.join("cache");
    let journal = dir.0.join("rollout-private.jsonl");
    fs::write(&journal, r#"{"type":"session_meta","payload":{"id":"fixture","instructions":"PRIVATE_PROMPT"}}
{"type":"response_item","payload":{"type":"reasoning","text":"PRIVATE_REASONING"}}
{"type":"response_item","payload":{"type":"function_call","name":"exec_command","arguments":"PRIVATE_COMMAND"}}
{"type":"response_item","payload":{"type":"custom_tool_call","name":"apply_patch","call_id":"c","input":"*** Begin Patch\n*** Update File: a.rs\n@@\n-old\n+PRIVATE_DIFF\n*** End Patch"}}
{"type":"response_item","payload":{"type":"custom_tool_call_output","call_id":"c","output":"Success. Updated the following files:\nPRIVATE_OUTPUT"}}
{"type":"event_msg","payload":{"type":"patch_apply_end","success":true,"changes":{"PRIVATE_PATH/b.rs":{"type":"add","content":"PRIVATE_FILE"}}}}
"#).unwrap();
    let sources =
        Sources::parse(["--codex".into(), journal.to_str().unwrap().into()].into_iter()).unwrap();
    let cold = sources.clone().open_in(Harness::Codex, Some(&cache));
    assert_eq!(cold.sessions[0].changes.len(), 2);
    let warm = sources.open_in(Harness::Codex, Some(&cache));
    let first = &warm.sessions[0].changes[0];
    assert!(
        warm.diff_request(first)
            .unwrap()
            .read()
            .unwrap()
            .contains("PRIVATE_DIFF")
    );
    let mut artifacts = 0;
    for entry in fs::read_dir(cache).unwrap() {
        let bytes = fs::read(entry.unwrap().path()).unwrap();
        assert!(!bytes.windows(8).any(|s| s == b"PRIVATE_"));
        artifacts += 1;
    }
    assert!(artifacts > 0);
}
