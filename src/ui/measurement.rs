//! Essai WSLg isolé, sans découverte automatique ni instrumentation du binaire livré.
use super::{AgentReplay, Page, sessions::DiffState};
use crate::imports::{Harness, Sources};
use gpui::{Context, Window};
use std::{
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};

static BYTES: AtomicU64 = AtomicU64::new(0);

pub(crate) fn record_bytes(count: u64) {
    BYTES.fetch_add(count, Ordering::Relaxed);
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
    if !view.copilot.loading
        && !view.codex.loading
        && let Some(mut sample) = CURRENT.take()
    {
        sample.imported = Some(sample.import_start.elapsed());
        CURRENT.set(Some(sample));
    }
}

pub(super) fn on_render(view: &AgentReplay, window: &mut Window, cx: &Context<AgentReplay>) {
    if view.copilot.loading || view.codex.loading {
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
    for browser in [&view.copilot, &view.codex] {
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
        if sample.name == "Démarrage" {
            start("Actualiser");
            entity.update(cx, |view, cx| {
                view.reload(cx);
                cx.notify();
            });
        } else {
            start("Édition");
            entity.update(cx, |view, cx| {
                view.page = Page::Harness(Harness::Codex);
                view.codex.open_latest();
                cx.notify();
            });
        }
    });
}

#[test]
#[ignore = "Fenêtre WSLg, à exécuter seule avec --ignored --nocapture"]
fn measure_home() {
    let sources = Sources::parse(
        [
            "--copilot",
            "tests/fixtures/copilot",
            "--otel",
            "tests/fixtures/copilot/otel.jsonl",
            "--codex",
            "tests/fixtures/codex",
            "--codex",
            "tests/fixtures/codex/exec.jsonl",
        ]
        .into_iter()
        .map(String::from),
    )
    .unwrap();
    start("Démarrage");
    crate::run(sources);
    assert!(CURRENT.take().is_none());
}
