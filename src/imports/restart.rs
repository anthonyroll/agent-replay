use super::{CacheStatus, Harness, Library, Session, Sources};
use crate::ui::measurement;
use std::{
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    process::Command,
};

pub(crate) struct Fixtures(pub PathBuf);

impl Fixtures {
    pub(crate) fn new() -> Self {
        // Le dossier peut aussi simuler une entrée de PATH sous Unix.
        let name = std::thread::current().name().unwrap().replace(':', "-");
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
        assert_eq!(
            codex.cache,
            match phase.as_str() {
                "cold" => CacheStatus::Created,
                "warm" => CacheStatus::Restored,
                "incompatible" => CacheStatus::RebuiltIncompatible,
                _ => CacheStatus::RebuiltDamaged,
            }
        );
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
        if phase == "warm" {
            assert_eq!(measurement::bytes(), 0);
        } else {
            assert!(measurement::bytes() > 0, "{phase}");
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
    let path = dir.0.join("agent-replay/codex-v1.json");
    for phase in [
        "cold",
        "warm",
        "incompatible",
        "warm",
        "truncated",
        "warm",
        "incomplete",
        "warm",
    ] {
        match phase {
            "incompatible" | "incomplete" => {
                let mut index: serde_json::Value =
                    serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
                if phase == "incompatible" {
                    index["format"] = 0.into();
                } else {
                    index["contributions"].as_array_mut().unwrap().pop();
                }
                fs::write(&path, index.to_string()).unwrap();
            }
            "truncated" => {
                let bytes = fs::read(&path).unwrap();
                fs::write(&path, &bytes[..bytes.len() / 2]).unwrap();
            }
            _ => {}
        }
        let status = Command::new(env::current_exe().unwrap())
            .args(["--exact", std::thread::current().name().unwrap()])
            .env("XDG_CACHE_HOME", &dir.0)
            .env("AGENT_REPLAY_TEST_PHASE", phase)
            .status()
            .unwrap();
        assert!(status.success(), "{phase}");
    }
}

#[test]
fn project_roots_only_use_attested_metadata_even_after_restart() {
    for (flag, harness, data) in [
        (
            "--codex",
            Harness::Codex,
            r#"{"type":"session_meta","payload":{"id":"a","cwd":"/atelier"}}
{"type":"event_msg","payload":{"type":"user_message","cwd":"/PRIVE","message":"/PRIVE"}}"#,
        ),
        (
            "--copilot",
            Harness::Copilot,
            r#"{"type":"session.start","data":{"sessionId":"a","context":{"cwd":"/atelier/src","gitRoot":"/atelier"}}}
{"type":"user.message","data":{"cwd":"/PRIVE","content":"/PRIVE"}}"#,
        ),
        (
            "--claude",
            Harness::Claude,
            r#"{"type":"user","sessionId":"a","cwd":"/atelier","message":{"cwd":"/PRIVE","content":"/PRIVE"}}"#,
        ),
        (
            "--antigravity",
            Harness::Antigravity,
            r#"{"type":"USER_INPUT","conversationId":"a","workspaceRoot":"/atelier","content":"/PRIVE"}"#,
        ),
    ] {
        let dir = Fixtures::new();
        let journal = dir.0.join("transcript.jsonl");
        let cache = dir.0.join("cache");
        fs::write(&journal, data).unwrap();
        let sources =
            Sources::parse([flag.to_owned(), journal.display().to_string()].into_iter()).unwrap();
        for expected in [CacheStatus::Created, CacheStatus::Restored] {
            let lib = sources.clone().open_in(harness, Some(&cache));
            assert_eq!(lib.cache, expected);
            assert_eq!(
                lib.sessions[0].roots.keys().collect::<Vec<_>>(),
                ["/atelier"]
            );
        }
        for file in fs::read_dir(cache).unwrap() {
            assert!(
                !fs::read_to_string(file.unwrap().path())
                    .unwrap()
                    .contains("PRIVE")
            );
        }
    }
}

#[test]
fn project_windows_roots_accept_the_extended_drive_prefix_but_not_relative_paths() {
    let dir = Fixtures::new();
    let path = r"C:\dossier\atelier";
    for (id, cwd) in [
        ("a", path),
        ("b", r"\\?\C:\dossier\atelier"),
        ("c", "dossier/atelier"),
    ] {
        let record = serde_json::json!({"type":"session_meta","payload":{"id":id,"cwd":cwd}});
        fs::write(
            dir.0.join(format!("rollout-{id}.jsonl")),
            record.to_string(),
        )
        .unwrap();
    }
    let sources =
        Sources::parse(["--codex".into(), dir.0.display().to_string()].into_iter()).unwrap();
    let library = sources.open_in(Harness::Codex, Some(&dir.0.join("cache")));
    assert_eq!(library.sessions.len(), 3);
    for s in &library.sessions {
        if s.id == "c" {
            assert!(s.roots.is_empty());
        } else {
            assert_eq!(s.roots.keys().collect::<Vec<_>>(), [path]);
        }
    }
}

#[test]
fn codex_profile_title_follows_renames_even_with_a_warm_cache() {
    let dir = Fixtures::new();
    let profile = dir.0.join(".codex");
    let sessions = profile.join("sessions/2026/12/10");
    fs::create_dir_all(&sessions).unwrap();
    let journal = sessions.join("rollout-demo.jsonl");
    fs::write(&journal, r#"{"type":"session_meta","payload":{"id":"demo","originator":"Codex Desktop","timestamp":"2026-12-10T09:00:00Z"}}"#).unwrap();
    let index = profile.join("session_index.jsonl");
    fs::write(
        &index,
        r#"{"id":"demo","thread_name":"Comparer les tarifs","updated_at":"2026-12-10T09:01:00Z"}
{"id":"autre","thread_name":"TITRE_PRIVE"}"#,
    )
    .unwrap();
    let cache = dir.0.join("cache");
    let open = |path: &Path| {
        Sources::parse(["--codex".into(), path.display().to_string()].into_iter())
            .unwrap()
            .open_in(Harness::Codex, Some(&cache))
    };
    let cold = open(&profile);
    assert_eq!(cold.sessions.len(), 1);
    assert_eq!(
        cold.sessions[0].title.as_deref(),
        Some("Comparer les tarifs")
    );
    let cached = fs::read_to_string(cache.join("codex-v1.json")).unwrap();
    assert!(!cached.contains("TITRE_PRIVE") && !cached.contains("Comparer les tarifs"));
    fs::write(
        &index,
        r#"{"id":"demo","thread_name":"Comparer les tarifs"}
{"id":"demo","thread_name":"Vérifier le total"}
{"id":"demo","thread_name":"  "}
{"id":"demo","thread_name":"coupé"#,
    )
    .unwrap();
    let warm = open(&profile);
    assert_eq!(warm.cache, CacheStatus::Restored);
    assert_eq!(warm.sessions[0].title.as_deref(), Some("Vérifier le total"));
    assert_eq!(
        warm.sessions[0].activity_at(),
        cold.sessions[0].activity_at()
    );
    assert!(open(&journal).sessions[0].title.is_none());
    assert!(open(&profile.join("sessions")).sessions[0].title.is_none());
    fs::remove_file(&index).unwrap();
    assert!(open(&profile).sessions[0].title.is_none());
    let outside = dir.0.join("ailleurs.jsonl");
    fs::write(&outside, r#"{"id":"demo","thread_name":"TITRE_PRIVE"}"#).unwrap();
    std::os::unix::fs::symlink(outside, index).unwrap();
    assert!(open(&profile).sessions[0].title.is_none());
}

#[test]
fn directory_titles_follow_renames_without_expanding_explicit_file_scope() {
    let dir = Fixtures::new();
    let cache = dir.0.join("cache");
    for (flag, harness, name, data, sidecar, first, renamed, foreign, fallback) in [
        (
            "--copilot",
            Harness::Copilot,
            "events.jsonl",
            r#"{"type":"session.start","data":{"sessionId":"a"}}"#,
            "workspace.yaml",
            "id: a\nsummary: 'L''ancien titre'\n",
            "summary: \"Nouveau titre\"\nid: a\n",
            "id: b\nsummary: Intrus\n",
            None,
        ),
        (
            "--claude",
            Harness::Claude,
            "a.jsonl",
            r#"{"type":"user","sessionId":"a"}
{"type":"ai-title","sessionId":"a","aiTitle":"Automatique"}"#,
            "a/custom-title.json",
            r#"{"customTitle":"L'ancien titre"}"#,
            r#"{"sessionId":"a","customTitle":"Nouveau titre"}"#,
            r#"{"sessionId":"b","customTitle":"Intrus"}"#,
            Some("Automatique"),
        ),
    ] {
        let folder = dir.0.join(flag);
        let journal = folder.join(name);
        let sidecar = folder.join(sidecar);
        fs::create_dir_all(sidecar.parent().unwrap()).unwrap();
        fs::write(&journal, data).unwrap();
        fs::write(&sidecar, first).unwrap();
        let open = |path: &Path| {
            Sources::parse([flag.into(), path.display().to_string()].into_iter())
                .unwrap()
                .open_in(harness, Some(&cache))
        };
        assert_eq!(
            open(&folder).sessions[0].title.as_deref(),
            Some("L'ancien titre")
        );
        fs::write(&sidecar, renamed).unwrap();
        let warm = open(&folder);
        assert_eq!(warm.cache, CacheStatus::Restored);
        assert_eq!(warm.sessions[0].title.as_deref(), Some("Nouveau titre"));
        assert_eq!(open(&journal).sessions[0].title.as_deref(), fallback);
        fs::write(&sidecar, foreign).unwrap();
        assert_eq!(open(&folder).sessions[0].title.as_deref(), fallback);
        fs::write(&sidecar, renamed).unwrap();
        let outside = folder.with_extension("outside");
        fs::rename(&sidecar, &outside).unwrap();
        assert_eq!(open(&folder).sessions[0].title.as_deref(), fallback);
        std::os::unix::fs::symlink(outside, sidecar).unwrap();
        assert_eq!(open(&folder).sessions[0].title.as_deref(), fallback);
    }
}

#[test]
fn only_explicit_session_titles_survive_a_warm_index() {
    for (flag, harness, data) in [
        (
            "--codex",
            Harness::Codex,
            r#"{"type":"session_meta","payload":{"id":"a","thread_name":null,"title":"Résumé"}}"#,
        ),
        (
            "--codex",
            Harness::Codex,
            r#"{"type":"session_meta","payload":{"id":"a","thread_name":" ","title":"Résumé"}}
{"type":"event_msg","payload":{"type":"thread_name_updated","thread_id":"a"}}
{"type":"event_msg","payload":{"type":"thread_name_updated","thread_id":"a","thread_name":""}}
{"type":"event_msg","payload":{"type":"thread_name_updated","thread_id":"a","thread_name":42}}"#,
        ),
        (
            "--codex",
            Harness::Codex,
            r#"{"type":"session_meta","payload":{"id":"a","title":"Ancien titre"}}
{"type":"event_msg","payload":{"type":"thread_name_updated","thread_id":"a","thread_name":"Résumé"}}
{"type":"event_msg","payload":{"type":"thread_name_updated","thread_id":"a","thread_name":null}}
{"type":"event_msg","payload":{"type":"thread_name_updated","thread_id":"b","thread_name":"TITRE_PRIVE"}}
{"type":"event_msg","payload":{"type":"user_message","title":"TITRE_PRIVE","message":"PROMPT_PRIVE"}}"#,
        ),
        (
            "--copilot",
            Harness::Copilot,
            r#"{"type":"session.start","data":{"sessionId":"a","title":"Ancien titre"}}
{"type":"session.title_changed","data":{"title":"Résumé"}}
{"type":"session.title_changed","data":{}}
{"type":"session.title_changed","data":{"title":" "}}
{"type":"session.title_changed","data":{"title":42}}
{"type":"session.title_changed","data":{"sessionId":"other","title":"TITRE_PRIVE"}}
{"type":"user.message","data":{"content":"PROMPT_PRIVE","title":"TITRE_PRIVE"}}"#,
        ),
        (
            "--copilot",
            Harness::Copilot,
            r#"{"type":"session.start","data":{"sessionId":"a"}}
{"type":"tool.execution_start","data":{"toolCallId":"1","toolName":"rename_session","arguments":{"title":"Résumé"}}}
{"type":"tool.execution_complete","data":{"toolCallId":"1","success":true}}
{"type":"tool.execution_start","data":{"toolCallId":"2","toolName":"rename_session","arguments":{"title":"TITRE_PRIVE"}}}
{"type":"tool.execution_complete","data":{"toolCallId":"2","success":false}}"#,
        ),
        (
            "--claude",
            Harness::Claude,
            r#"{"type":"ai-title","sessionId":"a","aiTitle":"Ancien titre"}
{"type":"ai-title","sessionId":"a","aiTitle":"Résumé"}
{"type":"ai-title","sessionId":"other","aiTitle":"TITRE_PRIVE"}
{"type":"user","sessionId":"a"}
{"type":"ai-title","sessionId":"a","isSidechain":true,"aiTitle":"TITRE_PRIVE"}"#,
        ),
        (
            "--claude",
            Harness::Claude,
            r#"{"type":"custom-title","sessionId":"other","customTitle":"TITRE_PRIVE"}
{"type":"user","sessionId":"a","message":{"content":"PROMPT_PRIVE"}}
{"type":"custom-title","sessionId":"a","customTitle":"Résumé"}
{"type":"custom-title","sessionId":"other","customTitle":"TITRE_PRIVE"}"#,
        ),
        (
            "--claude",
            Harness::Claude,
            r#"{"type":"custom-title","sessionId":"a","customTitle":"Résumé"}
{"type":"custom-title","sessionId":"other","customTitle":"TITRE_PRIVE"}
{"type":"ai-title","sessionId":"a","aiTitle":"Automatique"}
{"type":"user","sessionId":"a","message":{"content":"PROMPT_PRIVE"}}"#,
        ),
    ] {
        let dir = Fixtures::new();
        let journal = dir.0.join(format!("{flag}.jsonl"));
        let cache = dir.0.join("cache");
        fs::write(&journal, data).unwrap();
        let sources =
            Sources::parse([flag.to_owned(), journal.to_str().unwrap().into()].into_iter())
                .unwrap();
        for expected in [CacheStatus::Created, CacheStatus::Restored] {
            let lib = sources.clone().open_in(harness, Some(&cache));
            assert_eq!(lib.cache, expected);
            assert_eq!(lib.sessions[0].title.as_deref(), Some("Résumé"));
        }
        for file in fs::read_dir(cache).unwrap() {
            assert!(
                !fs::read_to_string(file.unwrap().path())
                    .unwrap()
                    .contains("_PRIVE")
            );
        }
    }
}

#[test]
fn new_harnesses_keep_their_own_threads_and_restore_only_metadata() {
    let dir = Fixtures::new();
    let cache = dir.0.join("cache");
    let sources = Sources::parse(
        [
            "--claude",
            "tests/fixtures/claude",
            "--claude",
            "tests/fixtures/claude/projet/shared.jsonl",
            "--antigravity",
            "tests/fixtures/antigravity-cli",
            "--codex",
            "tests/fixtures/codex",
            "--copilot",
            "tests/fixtures/copilot",
        ]
        .into_iter()
        .map(String::from),
    )
    .unwrap();
    for harness in Harness::ALL {
        let opened = sources.clone().open_in(harness, Some(&cache));
        assert_eq!(opened.cache, CacheStatus::Created, "{harness:?}");
        let before = measurement::thread_bytes();
        let warm = sources.clone().open_in(harness, Some(&cache));
        assert_eq!(warm.cache, CacheStatus::Restored);
        assert_eq!(measurement::thread_bytes(), before);
        let reference = sources.clone().load(harness);
        compare_threads(&warm, &warm.sessions, &reference.sessions);
        let root = &warm.sessions[warm.latest_index().unwrap()];
        match harness {
            Harness::Claude => {
                assert_eq!(root.id, "shared");
                assert_eq!(root.agents.len(), 1);
                assert_eq!(root.agents[0].stats.input.value, Some(8));
                assert_eq!(root.agents[0].changes.len(), 1);
                assert!(root.activity_at().starts_with("2026-12-10T12:05:01"));
                assert_eq!(root.stats.duration.value, Some(4000));
                assert_eq!(root.stats.input.value, Some(54));
                assert_eq!(root.stats.calls.value, Some(3));
                assert_eq!(root.stats.errors.value, Some(1));
                assert_eq!(root.changes.len(), 1);
                assert!(
                    warm.diff_request(&root.changes[0])
                        .unwrap()
                        .read()
                        .unwrap()
                        .contains("+DIFF_PRIVE")
                );
            }
            Harness::Antigravity => {
                assert_eq!(root.id, "shared");
                assert_eq!(root.source(), "Antigravity CLI");
                assert_eq!(root.stats.input.value, None);
                assert_eq!(root.stats.calls.value, Some(3));
                assert_eq!(root.stats.errors.value, Some(1));
                assert_eq!(root.changes.len(), 1);
                assert_eq!(root.changes[0].label, "stock.rs");
                assert!(warm.diff_request(&root.changes[0]).is_none());
            }
            _ => {}
        }
    }
    for file in fs::read_dir(cache).unwrap() {
        assert!(
            !fs::read_to_string(file.unwrap().path())
                .unwrap()
                .contains("_PRIVE")
        );
    }
}

#[test]
fn clearing_twice_only_removes_all_indexes_and_interrupted_writes() {
    let dir = Fixtures::new();
    let cache = dir.0.join("agent-replay");
    let journal = dir.0.join("events.jsonl");
    let fixture = include_bytes!("../../tests/fixtures/copilot/events.jsonl");
    fs::write(&journal, fixture).unwrap();
    let sources = Sources::parse(
        [
            "--copilot".into(),
            journal.to_str().unwrap().into(),
            "--codex".into(),
            "tests/fixtures/codex".into(),
            "--claude".into(),
            "tests/fixtures/claude".into(),
            "--antigravity".into(),
            "tests/fixtures/antigravity-cli".into(),
        ]
        .into_iter(),
    )
    .unwrap();
    sources.clear_in(&cache).unwrap();
    for harness in Harness::ALL {
        assert_eq!(
            sources.clone().open_in(harness, Some(&cache)).cache,
            CacheStatus::Created
        );
    }
    let temp = cache.join("codex-v1.123.tmp");
    fs::write(&temp, b"{").unwrap();
    fs::create_dir(cache.join("target")).unwrap();
    let unrelated = [
        "appearance.json",
        "motion.json",
        "target/build",
        "codex-v1.notes.tmp",
        "other.json",
    ];
    for name in unrelated {
        fs::write(cache.join(name), name).unwrap();
    }
    for _ in 0..2 {
        sources.clear_in(&cache).unwrap();
        assert!(!cache.join("codex-v1.json").exists());
        assert!(!cache.join("copilot-v1.json").exists());
        assert!(!cache.join("claude-v1.json").exists());
        assert!(!cache.join("antigravity-v1.json").exists());
        assert!(!temp.exists());
        assert!(fs::read(&journal).unwrap() == fixture);
        for name in unrelated {
            assert_eq!(fs::read_to_string(cache.join(name)).unwrap(), name);
        }
    }
    assert_eq!(
        sources.open_in(Harness::Copilot, Some(&cache)).cache,
        CacheStatus::Created
    );
}

#[test]
fn cache_failure_preserves_import_warnings_and_readable_diffs() {
    let dir = Fixtures::new();
    let journal = dir.0.join("events.jsonl");
    let fixture = include_str!("../../tests/fixtures/copilot/events.jsonl");
    fs::write(&journal, format!("invalid\n{fixture}")).unwrap();
    let sources =
        Sources::parse(["--copilot".into(), journal.to_str().unwrap().into()].into_iter()).unwrap();
    let reference = sources.clone().load(Harness::Copilot);
    assert_eq!(reference.warnings.len(), 1);
    assert!(reference.sessions[0].changes[0].diff.is_some());
    let blocked = dir.0.join("blocked");
    fs::write(&blocked, "occupied").unwrap();
    let cache = dir.0.join("cache");
    fs::create_dir(&cache).unwrap();
    let temp = cache.join(format!("copilot-v1.{}.tmp", std::process::id()));
    // Un temporaire préexistant impose l’échec de la création exclusive.
    fs::write(&temp, b"{").unwrap();
    for (directory, status) in [
        (&blocked, CacheStatus::Unavailable),
        (&cache, CacheStatus::Unavailable),
        (&dir.0, CacheStatus::Created),
        (&dir.0, CacheStatus::RebuiltDamaged),
        (&dir.0, CacheStatus::Restored),
    ] {
        if status == CacheStatus::RebuiltDamaged {
            fs::write(directory.join("copilot-v1.json"), b"{").unwrap();
        }
        let opened = sources.clone().open_in(Harness::Copilot, Some(directory));
        assert_eq!(opened.cache, status);
        assert_eq!(opened.warnings, reference.warnings);
        compare_threads(&opened, &opened.sessions, &reference.sessions);
    }
    assert!(sources.clear_in(&blocked).is_err());
    assert_eq!(fs::read_to_string(blocked).unwrap(), "occupied");
    assert_eq!(fs::read(temp).unwrap(), b"{");
}

fn compare_threads(library: &Library, actual: &[Session], expected: &[Session]) {
    assert_eq!(actual.len(), expected.len());
    for (a, b) in actual.iter().zip(expected) {
        assert_eq!(
            (&a.id, a.origin, &a.started_at),
            (&b.id, b.origin, &b.started_at)
        );
        assert_eq!(a.activity_at(), b.activity_at());
        assert_eq!(a.title, b.title);
        assert_eq!(a.systems, b.systems);
        assert_eq!(a.stats.cache_ratio(), b.stats.cache_ratio());
        assert_eq!(a.stats.failure_ratio(), b.stats.failure_ratio());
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

fn compare_refresh(sources: &Sources, harness: Harness, cache: &Path, max_bytes: u64) -> Library {
    let before = measurement::thread_bytes();
    let opened = sources.clone().open_in(harness, Some(cache));
    let read = measurement::thread_bytes() - before;
    let direct = sources.clone().load(harness);
    assert_eq!(opened.latest_index(), direct.latest_index());
    assert_eq!(opened.warnings, direct.warnings);
    assert_eq!(
        serde_json::to_value(&opened.sessions).unwrap(),
        serde_json::to_value(&direct.sessions).unwrap()
    );
    compare_threads(&opened, &opened.sessions, &direct.sessions);
    assert!(
        read <= max_bytes,
        "{read} octets lus pour {max_bytes} modifiés"
    );
    opened
}

#[test]
fn refresh_reads_only_changed_journals_and_completes_a_split_edit_once() {
    let dir = Fixtures::new();
    let cache = dir.0.join("cache");
    let journal = dir.0.join("rollout-cli.jsonl");
    let stable = dir.0.join("rollout-catalogue.jsonl");
    let initial = fs::copy(
        "tests/fixtures/codex/archived_sessions/rollout-cli.jsonl",
        &journal,
    )
    .unwrap();
    let other = fs::copy("tests/fixtures/statistics/rollout-catalogue.jsonl", &stable).unwrap();
    let copilot = fs::copy(
        "tests/fixtures/copilot/events.jsonl",
        dir.0.join("events.jsonl"),
    )
    .unwrap();
    let path = dir.0.to_str().unwrap();
    let sources = Sources::parse(
        ["--codex", path, "--copilot", path]
            .into_iter()
            .map(String::from),
    )
    .unwrap();
    compare_refresh(&sources, Harness::Copilot, &cache, copilot);
    let refresh = |limit| {
        let updated = compare_refresh(&sources, Harness::Codex, &cache, limit);
        compare_refresh(&sources, Harness::Copilot, &cache, 0);
        updated
    };
    assert_eq!(refresh(initial + other).cache, CacheStatus::Created);
    assert_eq!(refresh(0).cache, CacheStatus::Restored);
    let mut out = fs::OpenOptions::new().append(true).open(&journal).unwrap();
    let edit = concat!(
        "\n",
        r#"{"type":"item.completed","timestamp":"2026-12-11T09:00:00Z","#,
        r#""item":{"type":"file_change","id":"p2","status":"completed","#,
        r#""changes":[{"path":"new.rs","type":"add","content":"new"}]}}"#,
        "\n",
    );
    let (start, end) = edit.as_bytes().split_at(edit.len() / 2);
    out.write_all(start).unwrap();
    let partial = refresh(out.metadata().unwrap().len());
    assert_eq!(partial.warnings.len(), 1);
    assert_eq!(partial.sessions[0].id, "demo-catalogue");
    out.write_all(end).unwrap();
    for limit in [out.metadata().unwrap().len(), 0, 0] {
        let updated = refresh(limit);
        assert!(updated.warnings.is_empty());
        assert_eq!(updated.sessions[0].id, "demo-terminal");
        assert_eq!(updated.sessions[0].changes.len(), 2);
    }
    out.set_len(initial).unwrap();
    assert_eq!(refresh(initial).sessions[0].id, "demo-catalogue");
    let replacement = dir.0.join("replacement");
    let original = fs::read_to_string(&journal).unwrap();
    fs::write(&replacement, original.replace("stock > 0", "stock > 2")).unwrap();
    fs::rename(replacement, &journal).unwrap();
    let updated = refresh(initial);
    let edit = &updated.sessions[1].changes[0];
    assert!(
        updated
            .diff_request(edit)
            .unwrap()
            .read()
            .unwrap()
            .contains("stock > 2")
    );
    fs::remove_file(journal).unwrap();
    assert_eq!(refresh(0).sessions.len(), 1);
}

#[test]
fn refresh_regroups_copies_children_and_orphans_after_rebuilding_the_index() {
    let dir = Fixtures::new();
    let cache = dir.0.join("cache");
    let parent = dir.0.join("rollout-parent.jsonl");
    let copy = dir.0.join("rollout-copy.jsonl");
    let agent = dir.0.join("rollout-agent.jsonl");
    let root_size = fs::copy(
        "tests/fixtures/codex/sessions/2026/12/10/rollout-panier.jsonl",
        &parent,
    )
    .unwrap();
    let sources =
        Sources::parse(["--codex".into(), dir.0.to_str().unwrap().into()].into_iter()).unwrap();
    let refresh = |limit| compare_refresh(&sources, Harness::Codex, &cache, limit);
    let cold = refresh(root_size);
    let original = &cold.sessions[0];
    fs::write(cache.join("codex-v1.json"), b"{").unwrap();
    assert_eq!(refresh(root_size).cache, CacheStatus::RebuiltDamaged);
    assert_eq!(refresh(0).cache, CacheStatus::Restored);
    let child_size = fs::copy(
        "tests/fixtures/codex/sessions/2026/12/10/rollout-taxes.jsonl",
        &agent,
    )
    .unwrap();
    let family = refresh(child_size);
    let root = &family.sessions[0];
    assert!(root.activity_at() > original.activity_at());
    assert_eq!(root.stats.measures(), original.stats.measures());
    assert_eq!((root.changes.len(), root.agents[0].changes.len()), (1, 2));
    fs::copy(&parent, &copy).unwrap();
    let duplicated = refresh(root_size);
    assert_eq!(duplicated.sessions.len(), 1);
    assert_eq!(duplicated.sessions[0].changes.len(), 1);
    fs::remove_file(&copy).unwrap();
    assert_eq!(refresh(0).sessions[0].agents.len(), 1);
    fs::remove_file(&agent).unwrap();
    assert_eq!(refresh(0).sessions[0].activity_at(), original.activity_at());
    fs::copy(
        "tests/fixtures/codex/sessions/2026/12/10/rollout-taxes.jsonl",
        &agent,
    )
    .unwrap();
    refresh(child_size);
    fs::remove_file(parent).unwrap();
    let orphan = refresh(0);
    assert_eq!(orphan.latest_index(), None);
    assert_eq!(orphan.sessions[0].id, "demo-calcul");
}

#[test]
fn an_unreadable_source_does_not_hide_changes_or_prevent_reuse_of_healthy_journals() {
    let dir = Fixtures::new();
    let cache = dir.0.join("cache");
    let a = dir.0.join("a.jsonl");
    let b = dir.0.join("b.jsonl");
    let size_a = fs::copy("tests/fixtures/statistics/rollout-catalogue.jsonl", &a).unwrap();
    let size_b = fs::copy(
        "tests/fixtures/codex/archived_sessions/rollout-cli.jsonl",
        &b,
    )
    .unwrap();
    let sources = Sources::parse(
        [
            "--codex",
            a.to_str().unwrap(),
            "--codex",
            b.to_str().unwrap(),
        ]
        .into_iter()
        .map(String::from),
    )
    .unwrap();
    let refresh = |limit| compare_refresh(&sources, Harness::Codex, &cache, limit);
    assert_eq!(refresh(size_a + size_b).sessions.len(), 2);
    fs::remove_file(&b).unwrap();
    assert_eq!(refresh(0).sessions.len(), 1);
    std::os::unix::fs::symlink(&a, &b).unwrap();
    assert_eq!(refresh(0).warnings.len(), 1);
    fs::OpenOptions::new()
        .append(true)
        .open(&a)
        .unwrap()
        .write_all(b"\n?")
        .unwrap();
    assert_eq!(refresh(size_a + 2).warnings.len(), 2);
    assert_eq!(refresh(0).warnings.len(), 2);
    fs::remove_file(&b).unwrap();
    fs::copy(
        "tests/fixtures/codex/archived_sessions/rollout-cli.jsonl",
        &b,
    )
    .unwrap();
    assert_eq!(refresh(size_b).sessions.len(), 2);
    assert_eq!(refresh(0).warnings.len(), 1);
}

#[test]
fn refresh_reconciles_rotated_exports_and_removes_uncertain_attributions() {
    let dir = Fixtures::new();
    let cache = dir.0.join("cache");
    let journal = dir.0.join("events.jsonl");
    let child = dir.0.join("child.jsonl");
    let roots = dir.0.join("roots.jsonl");
    let extra = dir.0.join("extra.jsonl");
    let native = fs::copy("tests/fixtures/copilot/events.jsonl", &journal).unwrap();
    let tool = fs::copy("tests/fixtures/copilot/otel-child.jsonl", &child).unwrap();
    let refresh = |exports: &[&PathBuf], limit| {
        let mut args = vec!["--copilot".into(), journal.to_str().unwrap().into()];
        for path in exports {
            args.extend(["--otel".into(), path.to_str().unwrap().into()]);
        }
        let sources = Sources::parse(args.into_iter()).unwrap();
        compare_refresh(&sources, Harness::Copilot, &cache, limit)
    };
    let unassigned = refresh(&[&child], native + tool);
    assert_eq!(unassigned.warnings.len(), 1);
    let root_size = fs::copy("tests/fixtures/copilot/otel.jsonl", &roots).unwrap();
    let exports = [&child, &roots];
    let assigned = refresh(&exports, tool + root_size);
    let relecture = |lib: &Library| {
        lib.sessions
            .iter()
            .find(|s| s.id == "exemple-relecture")
            .unwrap()
            .tools
            .invoked
            .contains("grep")
    };
    assert!(relecture(&assigned));
    assert!(assigned.warnings.is_empty());
    let both = [&child, &roots, &extra];
    fs::copy(&child, &extra).unwrap();
    let rotated = refresh(&both, 2 * tool + root_size);
    assert_eq!(rotated.sessions[1].stats.calls.value, Some(1));
    fs::write(&child, "").unwrap();
    assert!(relecture(&refresh(&both, tool + root_size)));
    let conflict = r#"{"type":"span","traceId":"trace-b","spanId":"another","name":"chat","attributes":{"gen_ai.conversation.id":"other"}}"#;
    fs::write(&child, conflict).unwrap();
    let ambiguous = refresh(&both, tool + root_size + conflict.len() as u64);
    assert!(!relecture(&ambiguous));
    assert_eq!(ambiguous.warnings.len(), 1);
    let reduced = [&roots, &extra];
    assert!(relecture(&refresh(&reduced, tool + root_size)));
    fs::write(&journal, "invalid\n").unwrap();
    let exported = refresh(&reduced, 8);
    assert!(exported.sessions.iter().all(|s| !s.native && s.otel));
    assert_eq!(exported.warnings.len(), 2);
    assert!(relecture(&refresh(&reduced, 0)));
    fs::remove_file(&roots).unwrap();
    let missing = refresh(&reduced, tool);
    assert!(missing.sessions.is_empty());
    assert_eq!(missing.warnings.len(), 4);
    assert_eq!(refresh(&reduced, 0).warnings, missing.warnings);
    fs::copy("tests/fixtures/copilot/otel.jsonl", &roots).unwrap();
    assert!(relecture(&refresh(&reduced, tool + root_size)));
    assert!(relecture(&refresh(&reduced, 0)));
    let limited = refresh(&[], 0);
    assert!(limited.sessions.is_empty());
    assert_eq!(limited.warnings.len(), 2);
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
fn explicit_file_after_discovery_restricts_all_libraries_even_after_refresh() {
    if let Some(mode) = env::var_os("AGENT_REPLAY_TEST_SCOPE") {
        let broad = mode == "discovery";
        let sources = if broad {
            Sources::default()
        } else {
            let file = PathBuf::from(env::var_os("CODEX_HOME").unwrap())
                .join("archived_sessions/rollout-cli.jsonl");
            Sources::parse(["--codex".into(), file.to_str().unwrap().into()].into_iter()).unwrap()
        };
        for harness in [Harness::Claude, Harness::Antigravity] {
            for _ in 0..2 {
                let library = sources.clone().open(harness);
                assert_eq!(library.sessions.len(), usize::from(broad));
                assert!(library.warnings.is_empty());
            }
        }
        let copilot = sources.clone().open(Harness::Copilot);
        let codex = sources.open(Harness::Codex);
        if broad {
            assert_eq!(copilot.sessions.len(), 1);
            assert_eq!(codex.sessions.len(), 2);
        } else {
            assert!(copilot.sessions.is_empty());
            assert_eq!(codex.sessions.len(), 1);
            assert_eq!(codex.sessions[0].origin, super::Origin::Cli);
            assert_eq!(codex.cache, CacheStatus::Updated);
        }
        return;
    }
    let dir = Fixtures::new();
    let claude = dir.0.join(".claude/projects/projet");
    let agy = dir
        .0
        .join(".gemini/antigravity-ide/brain/shared/.system_generated/logs");
    fs::create_dir_all(&claude).unwrap();
    fs::create_dir_all(&agy).unwrap();
    fs::copy(
        "tests/fixtures/claude/projet/shared.jsonl",
        claude.join("shared.jsonl"),
    )
    .unwrap();
    fs::copy(
        "tests/fixtures/antigravity-cli/brain/shared/.system_generated/logs/transcript.jsonl",
        agy.join("transcript.jsonl"),
    )
    .unwrap();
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
            .env_clear()
            .env("HOME", &dir.0)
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
fn wsl_discovers_only_the_current_windows_account_from_any_directory() {
    if env::var_os("AGENT_REPLAY_TEST_WSL").is_some() {
        let sources = Sources::default();
        for harness in [Harness::Codex, Harness::Copilot] {
            let library = sources.clone().open(harness);
            assert!(library.warnings.is_empty(), "{:?}", library.warnings);
            let ids: Vec<_> = library.sessions.iter().map(|s| s.id.as_str()).collect();
            assert_eq!(ids, ["windows", "linux"], "{harness:?}");
            assert_eq!(library.sessions[0].systems.label(), "Windows");
            assert_eq!(library.sessions[1].systems.label(), "WSL");
            if harness == Harness::Codex {
                assert_eq!(
                    library.sessions[0].title.as_deref(),
                    Some("Suivre les commandes")
                );
                assert!(library.sessions[1].title.is_none());
            }
            let direct = sources.clone().load(harness);
            compare_threads(&library, &library.sessions, &direct.sessions);
        }
        return;
    }

    let dir = Fixtures::new();
    let home = dir.0.join("linux-user");
    let windows = dir.0.join("mnt/c/Users/Ada Martin");
    let other = dir.0.join("mnt/c/Users/linux-user");
    for (profile, id, day) in [
        (&home, "linux", 1),
        (&windows, "windows", 2),
        (&other, "private", 3),
    ] {
        let codex = profile.join(".codex/archived_sessions");
        let copilot = profile.join(".copilot/session-state/fil");
        fs::create_dir_all(&codex).unwrap();
        fs::create_dir_all(&copilot).unwrap();
        fs::write(codex.join("rollout-thread.jsonl"), format!(
            r#"{{"type":"session_meta","payload":{{"id":"{id}","source":"cli","timestamp":"2026-12-0{day}T08:00:00Z"}}}}"#
        )).unwrap();
        fs::write(copilot.join("events.jsonl"), format!(
            r#"{{"type":"session.start","timestamp":"2026-12-0{day}T08:00:00Z","data":{{"sessionId":"{id}"}}}}"#
        )).unwrap();
    }
    let project = windows.join("project");
    fs::write(
        windows.join(".codex/session_index.jsonl"),
        r#"{"id":"windows","thread_name":"Suivre les commandes"}
{"id":"linux","thread_name":"Mauvais profil"}"#,
    )
    .unwrap();
    let private = other.join("project");
    fs::create_dir(&project).unwrap();
    fs::create_dir(&private).unwrap();
    fs::copy(
        "tests/fixtures/copilot/otel.jsonl",
        private.join("private.jsonl"),
    )
    .unwrap();
    std::os::unix::fs::symlink(&private, home.join("exports")).unwrap();
    for cwd in [&home, &project, &dir.0, &private] {
        let status = Command::new(env::current_exe().unwrap())
            .args(["--exact", std::thread::current().name().unwrap()])
            .current_dir(cwd)
            .env_clear()
            .env("HOME", &home)
            .env("XDG_CACHE_HOME", dir.0.join("cache"))
            .env("WSL_DISTRO_NAME", "test")
            .env("AGENT_REPLAY_TEST_DRIVES", dir.0.join("mnt"))
            .env("PATH", windows.join("AppData/Local/Microsoft/WindowsApps"))
            .env(
                "COPILOT_OTEL_FILE_EXPORTER_PATH",
                home.join("exports/private.jsonl"),
            )
            .env("AGENT_REPLAY_TEST_WSL", "1")
            .status()
            .unwrap();
        assert!(status.success(), "{cwd:?}");
    }
}

#[test]
fn wsl_copies_update_their_systems_without_duplicating_edits() {
    if env::var_os("AGENT_REPLAY_TEST_COPIES").is_some() {
        let windows = PathBuf::from(env::var_os("USERPROFILE").unwrap());
        let home = PathBuf::from(env::var_os("HOME").unwrap());
        for (harness, path, count) in [
            (Harness::Codex, ".codex/sessions/rollout-cli.jsonl", 1),
            (
                Harness::Copilot,
                ".copilot/session-state/fil/events.jsonl",
                2,
            ),
        ] {
            let original = home.join(path);
            let copy = windows.join(path);
            let check = |label: &str| {
                let sources = Sources::default();
                let library = sources.clone().open(harness);
                let direct = sources.load(harness);
                compare_threads(&library, &library.sessions, &direct.sessions);
                assert_eq!(library.sessions.len(), 1);
                let session = &library.sessions[0];
                assert_eq!(session.systems.label(), label);
                assert_eq!(session.changes.len(), count);
                assert!(
                    library
                        .diff_request(&session.changes[0])
                        .unwrap()
                        .read()
                        .is_some()
                );
            };
            check("WSL + Windows");
            fs::remove_file(&copy).unwrap();
            check("WSL");
            fs::hard_link(&original, &copy).unwrap();
            check("WSL");
            fs::remove_file(&copy).unwrap();
            fs::copy(&original, &copy).unwrap();
            check("WSL + Windows");
            fs::remove_file(&original).unwrap();
            check("Windows");
            fs::copy(&copy, &original).unwrap();
            check("WSL + Windows");
        }
        return;
    }
    let dir = Fixtures::new();
    let home = dir.0.join("linux");
    let windows = dir.0.join("mnt/c/Users/Ada");
    for profile in [&home, &windows] {
        for (source, path) in [
            (
                "tests/fixtures/codex/archived_sessions/rollout-cli.jsonl",
                ".codex/sessions/rollout-cli.jsonl",
            ),
            (
                "tests/fixtures/copilot/events.jsonl",
                ".copilot/session-state/fil/events.jsonl",
            ),
        ] {
            let target = profile.join(path);
            fs::create_dir_all(target.parent().unwrap()).unwrap();
            fs::copy(source, target).unwrap();
        }
    }
    for _ in 0..2 {
        let status = Command::new(env::current_exe().unwrap())
            .args(["--exact", std::thread::current().name().unwrap()])
            .env_clear()
            .env("HOME", &home)
            .env("XDG_CACHE_HOME", dir.0.join("cache"))
            .env("WSL_INTEROP", "test")
            .env("USERPROFILE", &windows)
            .env("AGENT_REPLAY_TEST_DRIVES", dir.0.join("mnt"))
            .env("AGENT_REPLAY_TEST_COPIES", "1")
            .status()
            .unwrap();
        assert!(status.success());
    }
}

#[test]
fn wsl_explicit_scope_and_rotated_exports_keep_only_contributing_systems() {
    if env::var_os("AGENT_REPLAY_TEST_EXPORTS").is_some() {
        let windows = PathBuf::from(env::var_os("USERPROFILE").unwrap());
        let home = PathBuf::from(env::var_os("HOME").unwrap());
        let codex = home.join(".codex/sessions/rollout-cli.jsonl");
        let copilot = windows.join(".copilot/session-state/events.jsonl");
        let export = home.join("otel.jsonl");
        let child = windows.join("child.jsonl");
        let unknown = home.parent().unwrap().join("detached.jsonl");
        let explicit = |flag: &str, file: &Path| {
            Sources::parse([flag.to_owned(), file.to_str().unwrap().to_owned()].into_iter())
                .unwrap()
        };
        for (flag, file, expected, system) in [
            ("--codex", &codex, Harness::Codex, "WSL"),
            ("--copilot", &copilot, Harness::Copilot, "Windows"),
            ("--otel", &export, Harness::Copilot, "WSL"),
            ("--codex", &unknown, Harness::Codex, "Système inconnu"),
        ] {
            let broad = Sources::default();
            assert_eq!(broad.clone().open(Harness::Codex).sessions.len(), 1);
            let merged = broad.open(Harness::Copilot);
            assert_eq!(merged.sessions.len(), 2);
            assert_eq!(merged.sessions[0].systems.label(), "WSL + Windows");
            assert_eq!(merged.sessions[1].systems.label(), "WSL");
            for _ in 0..2 {
                for harness in Harness::ALL {
                    let sources = explicit(flag, file);
                    let library = sources.clone().open(harness);
                    let direct = sources.load(harness);
                    compare_threads(&library, &library.sessions, &direct.sessions);
                    if harness == expected {
                        assert_eq!(library.sessions.len(), if flag == "--otel" { 2 } else { 1 });
                        for s in &library.sessions {
                            assert_eq!(s.systems.label(), system);
                            assert_eq!(s.otel, flag == "--otel");
                            assert_eq!(s.native, flag != "--otel");
                        }
                    } else {
                        assert!(library.sessions.is_empty());
                    }
                }
            }
        }
        let mixed = Sources::parse(
            [
                "--codex",
                codex.to_str().unwrap(),
                "--codex",
                unknown.to_str().unwrap(),
            ]
            .into_iter()
            .map(String::from),
        )
        .unwrap();
        for _ in 0..2 {
            let lib = mixed.clone().open(Harness::Codex);
            assert_eq!(lib.sessions.len(), 1);
            assert_eq!(lib.sessions[0].systems.label(), "WSL + Système inconnu");
            assert_eq!(lib.journals.unwrap().label(), "WSL + Système inconnu");
        }
        let rotated = Sources::parse(
            [
                "--otel",
                export.to_str().unwrap(),
                "--otel",
                child.to_str().unwrap(),
            ]
            .into_iter()
            .map(String::from),
        )
        .unwrap();
        for _ in 0..2 {
            let lib = rotated.clone().open(Harness::Copilot);
            let system = |id: &str| {
                lib.sessions
                    .iter()
                    .find(|s| s.id == id)
                    .unwrap()
                    .systems
                    .label()
            };
            assert_eq!(system("exemple-facturation"), "WSL");
            assert_eq!(system("exemple-relecture"), "WSL + Windows");
        }
        let partial = Sources::parse(
            [
                "--otel",
                export.to_str().unwrap(),
                "--otel",
                windows.to_str().unwrap(),
            ]
            .into_iter()
            .map(String::from),
        )
        .unwrap()
        .open(Harness::Copilot);
        assert!(!partial.warnings.is_empty());
        assert_eq!(partial.sessions.len(), 2);
        assert_eq!(partial.journals, Some(super::Systems::WSL));
        return;
    }
    let dir = Fixtures::new();
    let home = dir.0.join("linux");
    let windows = dir.0.join("mnt/c/Users/Ada");
    for (fixture, target) in [
        (
            "codex/archived_sessions/rollout-cli.jsonl",
            home.join(".codex/sessions/rollout-cli.jsonl"),
        ),
        (
            "codex/archived_sessions/rollout-cli.jsonl",
            dir.0.join("detached.jsonl"),
        ),
        (
            "copilot/events.jsonl",
            windows.join(".copilot/session-state/events.jsonl"),
        ),
        ("copilot/otel.jsonl", home.join("otel.jsonl")),
        ("copilot/otel-child.jsonl", windows.join("child.jsonl")),
    ] {
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::copy(Path::new("tests/fixtures").join(fixture), target).unwrap();
    }
    for _ in 0..2 {
        let status = Command::new(env::current_exe().unwrap())
            .args(["--exact", std::thread::current().name().unwrap()])
            .env_clear()
            .env("HOME", &home)
            .env("XDG_CACHE_HOME", dir.0.join("cache"))
            .env("WSL_INTEROP", "test")
            .env("USERPROFILE", &windows)
            .env("COPILOT_OTEL_FILE_EXPORTER_PATH", home.join("otel.jsonl"))
            .env("AGENT_REPLAY_TEST_DRIVES", dir.0.join("mnt"))
            .env("AGENT_REPLAY_TEST_EXPORTS", "1")
            .status()
            .unwrap();
        assert!(status.success());
    }
}

#[test]
fn wsl_refresh_retries_windows_and_distinguishes_installations_from_history() {
    use super::Systems;
    use std::os::unix::fs::PermissionsExt;

    if let Ok(mode) = env::var("AGENT_REPLAY_TEST_RECOVERY") {
        let windows = PathBuf::from(env::var_os("USERPROFILE").unwrap());
        let sources = Sources::default();
        let open = |harness| sources.clone().open(harness);
        let local = open(Harness::Copilot);
        assert_eq!(local.sessions.len(), 1);
        assert_eq!(local.windows_unavailable, mode != "linux");
        assert_eq!(local.installed, None);
        let empty = open(Harness::Codex);
        assert!(empty.sessions.is_empty());
        assert_eq!(
            empty.installed,
            Some(if mode == "linux" {
                Systems::LINUX
            } else {
                Systems::WSL
            })
        );
        assert_eq!(empty.journals, None);
        if mode == "reconnect" {
            fs::rename(windows.with_file_name("offline"), &windows).unwrap();
            let alias = PathBuf::from(env::var_os("HOME").unwrap()).join(".local/bin/copilot");
            std::os::unix::fs::symlink(
                windows.join("AppData/Local/Microsoft/WindowsApps/copilot.exe"),
                alias,
            )
            .unwrap();
            let codex = open(Harness::Codex);
            assert!(!codex.windows_unavailable);
            assert_eq!(codex.installed, Some(Systems::WSL));
            assert_eq!(codex.journals, Some(Systems::WINDOWS));
            assert_eq!(codex.sessions.len(), 1);
            let copilot = open(Harness::Copilot);
            assert_eq!(copilot.installed, Some(Systems::WINDOWS));
            assert_eq!(copilot.journals, Some(Systems::WSL));
            assert!(copilot.warnings.is_empty());
        }
        return;
    }
    let dir = Fixtures::new();
    let home = dir.0.join("home/ada");
    let guest_bin = dir.0.join("home/guest/.local/bin");
    let windows = dir.0.join("mnt/c/Users/Ada");
    let other = windows.with_file_name("Guest");
    for (profile, path, source) in [
        (
            &home,
            ".copilot/session-state/events.jsonl",
            "copilot/events.jsonl",
        ),
        (
            &windows,
            ".codex/sessions/rollout-cli.jsonl",
            "codex/archived_sessions/rollout-cli.jsonl",
        ),
        (
            &other,
            ".codex/sessions/rollout-cli.jsonl",
            "codex/archived_sessions/rollout-cli.jsonl",
        ),
    ] {
        let file = profile.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::copy(Path::new("tests/fixtures").join(source), file).unwrap();
    }
    let apps = "AppData/Local/Microsoft/WindowsApps";
    for exe in [
        home.join(".local/bin/codex"),
        guest_bin.join("copilot"),
        windows.join(apps).join("copilot.exe"),
        other.join(apps).join("copilot.exe"),
    ] {
        fs::create_dir_all(exe.parent().unwrap()).unwrap();
        fs::write(&exe, "simulation").unwrap();
        fs::set_permissions(exe, fs::Permissions::from_mode(0o700)).unwrap();
    }
    for mode in ["ambiguous", "linux", "reconnect"] {
        let mut command = Command::new(env::current_exe().unwrap());
        command
            .args(["--exact", std::thread::current().name().unwrap()])
            .env_clear()
            .env("HOME", &home)
            .env("XDG_CACHE_HOME", dir.0.join("cache"))
            .env("USERPROFILE", &windows)
            .env("AGENT_REPLAY_TEST_DRIVES", dir.0.join("mnt"))
            .env("AGENT_REPLAY_TEST_RECOVERY", mode);
        if mode != "linux" {
            command.env("WSL_DISTRO_NAME", "test");
        }
        if mode == "ambiguous" {
            command.env(
                "PATH",
                env::join_paths([other.join(apps), guest_bin.clone()]).unwrap(),
            );
        } else if mode == "reconnect" {
            fs::rename(&windows, windows.with_file_name("offline")).unwrap();
            command.env("PATH", windows.join(apps));
        }
        assert!(command.status().unwrap().success(), "{mode}");
    }
}

#[test]
fn cached_claude_tokens_and_unconfirmed_writes_stay_distinct() {
    let dir = Fixtures::new();
    let journal = dir.0.join("test.jsonl");
    fs::write(&journal, r#"{"type":"assistant","sessionId":"a","message":{"id":"m1","usage":{"input_tokens":8,"cache_read_input_tokens":15,"cache_creation_input_tokens":2,"output_tokens":3},"content":[{"type":"tool_use","id":"e","name":"Edit","input":{"file_path":"a.rs"}}]}}
{"type":"user","sessionId":"a","message":{"content":[{"type":"tool_result","tool_use_id":"e","is_error":"malforme"}]}}
"#).unwrap();
    let sources =
        Sources::parse(["--claude".into(), journal.to_str().unwrap().into()].into_iter()).unwrap();
    let library = sources.load(Harness::Claude);
    let root = &library.sessions[0];
    assert_eq!(root.stats.input.value, Some(8));
    assert!(root.stats.input.partial);
    assert_eq!(root.stats.errors.value, None);
    assert!(root.changes.is_empty());
}

#[test]
fn a_detached_copy_uses_the_antigravity_conversation_when_it_is_unique() {
    let dir = Fixtures::new();
    let original =
        "tests/fixtures/antigravity-cli/brain/shared/.system_generated/logs/transcript.jsonl";
    let copy = dir.0.join("copie.jsonl");
    fs::copy(original, &copy).unwrap();
    let sources = Sources::parse(
        [
            "--antigravity",
            original,
            "--antigravity",
            copy.to_str().unwrap(),
        ]
        .into_iter()
        .map(String::from),
    )
    .unwrap();
    let cache = dir.0.join("cache");
    sources.clone().open_in(Harness::Antigravity, Some(&cache));
    let warm = compare_refresh(&sources, Harness::Antigravity, &cache, 0);
    assert_eq!(warm.sessions.len(), 1);
    assert_eq!(warm.sessions[0].id, "shared");
    assert_eq!(warm.sessions[0].source(), "Antigravity CLI");
    assert_eq!(warm.sessions[0].changes.len(), 1);
}

#[test]
fn antigravity_discovery_ignores_links_and_rejects_unknown_step_formats() {
    let dir = Fixtures::new();
    let brain = dir.0.join("brain");
    let conversation = brain.join("copie");
    let outside = dir.0.join("autre");
    fs::create_dir_all(&conversation).unwrap();
    fs::create_dir_all(outside.join("logs")).unwrap();
    fs::write(
        outside.join("logs/transcript.jsonl"),
        r#"{"type":"USER_INPUT","step_index":0,"content":"PROMPT_PRIVE"}"#,
    )
    .unwrap();
    std::os::unix::fs::symlink(&outside, conversation.join(".system_generated")).unwrap();
    let unknown = brain.join("inconnue/.system_generated/logs");
    fs::create_dir_all(&unknown).unwrap();
    fs::write(
        unknown.join("transcript.jsonl"),
        r#"{"type":"INCONNU_PRIVE","step_index":0}"#,
    )
    .unwrap();
    let sources =
        Sources::parse(["--antigravity".into(), brain.to_str().unwrap().into()].into_iter())
            .unwrap();
    let library = sources.load(Harness::Antigravity);
    assert!(library.sessions.is_empty());
    assert!(!library.warnings.is_empty());
    assert!(library.warnings.iter().all(|w| !w.contains("_PRIVE")));
}

#[test]
fn antigravity_keeps_agent_diffs_separate_and_rejects_ambiguous_results() {
    let dir = Fixtures::new();
    let root = dir.0.join("root.jsonl");
    let child = dir.0.join("child.jsonl");
    fs::write(&root, r#"{"type":"PLANNER_RESPONSE","conversationId":"main","step_index":1,"created_at":"2026-12-10T12:00:00Z","tool_calls":[{"name":"write_to_file","args":{"TargetFile":"a.rs"}},{"name":"write_to_file","args":{"TargetFile":"b.rs"}}]}
{"type":"CODE_ACTION","step_index":2,"source":"MODEL","status":"DONE"}
"#).unwrap();
    fs::write(&child, r#"{"type":"PLANNER_RESPONSE","conversationId":"aux","rootConversationId":"main","step_index":5,"tool_calls":[{"name":"replace_file_content","args":{"TargetFile":"test.rs"}}]}
{"type":"CODE_ACTION","step_index":6,"source":"MODEL","status":"DONE","created_at":"2026-12-10T12:01:00Z","diff":"@@ -1 +1 @@\n-avant\n+DIFF_PRIVE\n"}
"#).unwrap();
    let sources = Sources::parse(
        [
            "--antigravity",
            root.to_str().unwrap(),
            "--antigravity",
            child.to_str().unwrap(),
        ]
        .into_iter()
        .map(String::from),
    )
    .unwrap();
    let cache = dir.0.join("cache");
    sources.clone().open_in(Harness::Antigravity, Some(&cache));
    let warm = compare_refresh(&sources, Harness::Antigravity, &cache, 0);
    let main = &warm.sessions[0];
    assert!(main.changes.is_empty());
    assert!(main.activity_at().starts_with("2026-12-10T12:01:00"));
    let change = &main.agents[0].changes[0];
    assert!(
        warm.diff_request(change)
            .unwrap()
            .read()
            .unwrap()
            .contains("+DIFF_PRIVE")
    );
    assert!(
        !fs::read_to_string(cache.join("antigravity-v1.json"))
            .unwrap()
            .contains("DIFF_PRIVE")
    );
    fs::write(child, "{}\n").unwrap();
    assert!(warm.diff_request(change).unwrap().read().is_none());
}

#[test]
fn copied_transcripts_and_damaged_lines_do_not_add_edits_or_expose_content() {
    let dir = Fixtures::new();
    let cache = dir.0.join("cache");
    for (flag, harness, original) in [
        (
            "--claude",
            Harness::Claude,
            "tests/fixtures/claude/projet/shared.jsonl",
        ),
        (
            "--antigravity",
            Harness::Antigravity,
            "tests/fixtures/antigravity-cli/brain/shared/.system_generated/logs/transcript.jsonl",
        ),
    ] {
        let path = dir
            .0
            .join("copie/brain/shared/.system_generated/logs/transcript.jsonl");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut bytes = fs::read(original).unwrap();
        bytes.extend_from_slice(b"\nINCONNU_PRIVE\n");
        fs::write(&path, &bytes).unwrap();
        let sources = Sources::parse(
            [flag, original, flag, path.to_str().unwrap()]
                .into_iter()
                .map(String::from),
        )
        .unwrap();
        assert_eq!(sources.initial(), Some(harness));
        let opened = sources.clone().open_in(harness, Some(&cache));
        assert_eq!(opened.sessions.len(), 1);
        assert_eq!(opened.sessions[0].changes.len(), 1);
        assert_eq!(opened.sessions[0].stats.calls.value, Some(3));
        assert_eq!(opened.warnings.len(), 1);
        assert!(!opened.warnings[0].contains("_PRIVE"));
        compare_refresh(&sources, harness, &cache, 0);
        fs::write(&path, b"INCONNU_PRIVE\n").unwrap();
        let refreshed = compare_refresh(&sources, harness, &cache, 15);
        assert_eq!(refreshed.sessions.len(), 1);
        assert!(refreshed.warnings.iter().all(|w| !w.contains("_PRIVE")));
        for file in fs::read_dir(&cache).unwrap() {
            assert!(
                !fs::read_to_string(file.unwrap().path())
                    .unwrap()
                    .contains("_PRIVE")
            );
        }
        sources.clear_in(&cache).unwrap();
        assert!(fs::read_dir(&cache).unwrap().next().is_none());
        assert_eq!(fs::read(&path).unwrap(), b"INCONNU_PRIVE\n");
    }
}

#[test]
fn a_missing_explicit_journal_cannot_be_created_by_the_other_index() {
    let dir = Fixtures::new();
    let journal = dir.0.join("copilot-v1.json");
    let sources = Sources::parse(
        [
            "--codex",
            journal.to_str().unwrap(),
            "--copilot",
            "tests/fixtures/copilot",
        ]
        .into_iter()
        .map(String::from),
    )
    .unwrap();
    let direct = sources.clone().load(Harness::Codex);
    let copilot = sources.clone().open_in(Harness::Copilot, Some(&dir.0));
    assert_eq!(copilot.sessions.len(), 1);
    let codex = sources.open_in(Harness::Codex, Some(&dir.0));
    assert_eq!(codex.warnings, direct.warnings);
    assert!(!journal.exists());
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
    sources.clone().open_in(Harness::Copilot, Some(&dir.0));
    assert!(sources.clear_in(&dir.0).is_err());
    assert!(fs::read(&path).unwrap() == fixture);
}

#[test]
fn a_cache_directory_link_never_redirects_index_writes_or_deletion() {
    let dir = Fixtures::new();
    let cache = dir.0.join("cache");
    let other = dir.0.join("other");
    fs::create_dir(&other).unwrap();
    std::os::unix::fs::symlink(&other, &cache).unwrap();
    let path = other.join("codex-v1.json");
    fs::write(&path, "unrelated").unwrap();
    let sources =
        Sources::parse(["--codex".into(), "tests/fixtures/codex".into()].into_iter()).unwrap();
    assert_eq!(
        sources.clone().open_in(Harness::Codex, Some(&cache)).cache,
        CacheStatus::Unavailable
    );
    assert!(sources.clear_in(&cache).is_err());
    assert_eq!(fs::read_to_string(path).unwrap(), "unrelated");
}

#[test]
fn import_during_exclusive_cache_access_cannot_republish_an_index() {
    let dir = Fixtures::new();
    let sources =
        Sources::parse(["--copilot".into(), "tests/fixtures/copilot".into()].into_iter()).unwrap();
    let guard = fs::File::open(&dir.0).unwrap();
    guard.lock().unwrap();
    let opened = sources.clone().open_in(Harness::Copilot, Some(&dir.0));
    guard.unlock().unwrap();
    assert_eq!(opened.sessions.len(), 1);
    assert!(fs::read_dir(&dir.0).unwrap().next().is_none());
    assert_eq!(
        sources.open_in(Harness::Copilot, Some(&dir.0)).cache,
        CacheStatus::Created
    );
}

#[test]
fn another_readers_lock_prevents_a_false_success_when_clearing() {
    let dir = Fixtures::new();
    let sources =
        Sources::parse(["--copilot".into(), "tests/fixtures/copilot".into()].into_iter()).unwrap();
    sources.clone().open_in(Harness::Copilot, Some(&dir.0));
    let reader = fs::File::open(&dir.0).unwrap();
    reader.lock_shared().unwrap();
    assert!(sources.clear_in(&dir.0).is_err());
    assert!(dir.0.join("copilot-v1.json").is_file());
    reader.unlock().unwrap();
    sources.clear_in(&dir.0).unwrap();
    assert!(fs::read_dir(&dir.0).unwrap().next().is_none());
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
    let assert_private = || {
        let mut artifacts = 0;
        for entry in fs::read_dir(&cache).unwrap() {
            let bytes = fs::read(entry.unwrap().path()).unwrap();
            assert!(!bytes.windows(8).any(|s| s == b"PRIVATE_"));
            artifacts += 1;
        }
        assert!(artifacts > 0);
    };
    assert_eq!(cold.cache, CacheStatus::Created);
    assert_private();
    let warm = sources.clone().open_in(Harness::Codex, Some(&cache));
    assert_eq!(warm.cache, CacheStatus::Restored);
    let first = &warm.sessions[0].changes[0];
    assert!(
        warm.diff_request(first)
            .unwrap()
            .read()
            .unwrap()
            .contains("PRIVATE_DIFF")
    );
    assert_private();

    fs::write(cache.join("codex-v1.json"), b"{").unwrap();
    let rebuilt = sources.open_in(Harness::Codex, Some(&cache));
    assert_eq!(rebuilt.cache, CacheStatus::RebuiltDamaged);
    assert_eq!(rebuilt.sessions[0].changes.len(), 2);
    assert_private();
}
