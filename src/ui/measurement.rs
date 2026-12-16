//! Essai WSLg isolé, sans découverte automatique ni instrumentation du binaire livré.
use super::{AgentReplay, Page, sessions::DiffState};
use crate::imports::{Harness, Sources};
use gpui_kit::{Context, Window};
use std::{
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};

static BYTES: AtomicU64 = AtomicU64::new(0);

// Les comparaisons d’import synchrones s’exécutent en parallèle avec d’autres tests.
thread_local! {
    static THREAD_BYTES: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

pub(crate) fn record_bytes(count: u64) {
    BYTES.fetch_add(count, Ordering::Relaxed);
    THREAD_BYTES.set(THREAD_BYTES.get() + count);
}

pub(crate) fn thread_bytes() -> u64 {
    THREAD_BYTES.get()
}

pub(crate) fn bytes() -> u64 {
    BYTES.load(Ordering::Relaxed)
}

struct Sample {
    name: &'static str,
    start: Instant,
    import_start: Instant,
    imported: Option<Duration>,
}

thread_local! {
    static CURRENT: std::cell::Cell<Option<Sample>> = const { std::cell::Cell::new(None) };
}

fn start(name: &'static str) {
    BYTES.store(0, Ordering::Relaxed);
    let start = Instant::now();
    CURRENT.set(Some(Sample {
        name,
        start,
        import_start: start,
        imported: None,
    }));
}

pub(super) fn active() -> bool {
    let sample = CURRENT.take();
    let active = sample.is_some();
    CURRENT.set(sample);
    active
}

pub(super) fn importing() {
    if let Some(mut sample) = CURRENT.take() {
        sample.import_start = Instant::now();
        CURRENT.set(Some(sample));
    }
}

pub(super) fn loaded(view: &AgentReplay) {
    if !view.loading()
        && let Some(mut sample) = CURRENT.take()
    {
        sample.imported = Some(sample.import_start.elapsed());
        CURRENT.set(Some(sample));
    }
}

pub(super) fn on_render(view: &AgentReplay, window: &mut Window, cx: &Context<AgentReplay>) {
    if view.loading() || view.cache_action.busy() {
        return;
    }
    let Some(sample) = CURRENT.take() else { return };
    if sample.name == "Édition" {
        match &view.codex.diff {
            DiffState::Loading => CURRENT.set(Some(sample)),
            DiffState::Ready(raw) => {
                assert!(!raw.is_empty() && bytes() > 0);
                window.on_next_frame(|_, cx| {
                    println!("Édition Codex · {} octets", bytes());
                    cx.quit();
                });
            }
            _ => panic!("La dernière édition Codex doit avoir un diff"),
        }
        return;
    }
    for browser in view.all_browsers() {
        let library = browser.library.as_ref().unwrap();
        assert!(library.warnings.is_empty() && library.latest_index().is_some());
    }
    let entity = cx.entity();
    window.on_next_frame(move |_, cx| {
        println!(
            "{} · avant import {:?} · import {:?} · accueil {:?} · {} octets",
            sample.name,
            sample.import_start.duration_since(sample.start),
            sample.imported.unwrap(),
            sample.start.elapsed(),
            bytes()
        );
        entity.update(cx, |view, cx| {
            advance(sample.name, view, cx);
            view.selection_changed(cx);
        });
    });
}

fn advance(phase: &str, view: &mut AgentReplay, cx: &mut Context<AgentReplay>) {
    match phase {
        "Démarrage" => {
            start("Actualiser");
            view.reload(cx);
        }
        "Avant vidage" => {
            // Imposer une reconstruction pendant l’actualisation.
            assert_eq!(
                std::fs::read_dir(test_cache()).unwrap().count(),
                Harness::ALL.len()
            );
            view.sources.clear_cache().unwrap();
            start("Vidage");
            view.reload(cx);
            view.clear_cache(cx);
        }
        "Vidage" | "Actualiser" => {
            if phase == "Vidage" {
                assert!(bytes() > 0);
                assert!(std::fs::read_dir(test_cache()).unwrap().next().is_none());
                assert!(view.cache_action == super::CacheAction::Cleared);
            }
            start("Édition");
            view.page = Page::Harness(Harness::Codex);
            view.codex.open_latest();
            view.codex.open_changes();
        }
        _ => unreachable!("Étape inconnue"),
    }
}

fn fixtures() -> Sources {
    Sources::parse(
        [
            "--copilot",
            "tests/fixtures/copilot",
            "--otel",
            "tests/fixtures/copilot/otel.jsonl",
            "--codex",
            "tests/fixtures/codex",
            "--codex",
            "tests/fixtures/codex/exec.jsonl",
            "--claude",
            "tests/fixtures/claude",
            "--antigravity",
            "tests/fixtures/antigravity-cli",
        ]
        .into_iter()
        .map(String::from),
    )
    .unwrap()
}

#[test]
#[ignore = "Fenêtre WSLg, à exécuter seule avec --ignored --nocapture"]
fn measure_home() {
    start("Démarrage");
    crate::run(fixtures());
    assert!(CURRENT.take().is_none());
}

fn test_cache() -> std::path::PathBuf {
    let root = std::path::PathBuf::from(std::env::var_os("XDG_CACHE_HOME").unwrap());
    assert!(root.is_absolute() && root.starts_with(std::env::temp_dir()));
    root.join("agent-replay")
}

#[test]
#[ignore = "Fenêtre WSLg, XDG_CACHE_HOME doit être un dossier temporaire neuf"]
fn clear_during_refresh() {
    // Refuser tout cache préexistant, même temporaire.
    std::fs::create_dir(test_cache()).unwrap();
    start("Avant vidage");
    crate::run(fixtures());
    assert!(CURRENT.take().is_none());
}
