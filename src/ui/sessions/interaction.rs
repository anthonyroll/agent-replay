use super::{AgentReplay, Harness, Session, Sources};
use crate::ui::{Appearance, Page};
use gpui_kit::{
    AnyWindowHandle, App, AppContext, Bounds, Entity, MouseButton, Role, TestAppContext, Window,
    WindowBounds, WindowOptions, px, size,
    test::{TestEventExt, TestQueryExt, TestWindowExt},
};

#[gpui_kit::test]
async fn claude_project_opens_with_its_own_threads(cx: &mut TestAppContext) {
    let sources = Sources::parse(
        ["--claude", "tests/fixtures/claude"]
            .into_iter()
            .map(String::from),
    )
    .unwrap();
    let harness = sources.initial().unwrap();
    assert_eq!(harness.label(), "Claude Code");
    let (handle, view) = open_fixture(cx, 820., 480., Appearance::default(), 0).await;
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, _| {
            view.browser(harness).replace_library(sources.load(harness))
        });
        window.render_frame(cx);
        click_label(window, "Accueil", cx);
        open_recent(window, cx, "recent-claude", "Claude Code");
        click_label(window, "Sous-agents (1)", cx);
        assert_eq!(
            window
                .within("agent-list")
                .find_all_by_role(Role::ListBoxOption)
                .len(),
            1
        );
    })
    .unwrap();
}

#[gpui_kit::test]
async fn harness_tabs_keep_their_name_and_keyboard_path_without_installations(
    cx: &mut TestAppContext,
) {
    let (handle, view) = open_fixture(cx, 820., 480., Appearance::default(), 0).await;
    cx.update_window(handle, |_, window, cx| {
        for installed in [
            vec![],
            vec![Harness::Codex, Harness::Claude],
            Harness::ALL.to_vec(),
        ] {
            view.update(cx, |view, cx| {
                view.installed.clone_from(&installed);
                cx.notify();
            });
            window.render_frame(cx);
            click_label(window, "Accueil", cx);
            for harness in Harness::ALL {
                let tab = window.find_by_label(harness.label());
                assert!(tab.visible());
                let width = tab.bounds().size.width;
                assert_eq!(
                    width > px(48.),
                    installed.contains(&harness),
                    "{}",
                    harness.label()
                );
                assert!(tab.bounds().right() <= window.find("appearance").bounds().left());
                click_label(window, harness.label(), cx);
                let selected = window.find_by_label(harness.label());
                assert_eq!(selected.selected(), Some(true));
                assert_eq!(
                    selected.bounds().size.width > px(48.),
                    installed.contains(&harness)
                );
            }
            click_label(window, "Accueil", cx);
            for harness in Harness::ALL {
                window.press("right", cx);
                window.press("enter", cx);
                assert_eq!(window.find_by_label(harness.label()).selected(), Some(true));
            }
        }
    })
    .unwrap();
}

#[gpui_kit::test]
async fn compare_claude_and_antigravity_with_the_same_id(cx: &mut TestAppContext) {
    let (handle, view) = open_fixture(cx, 820., 480., Appearance::default(), 0).await;
    let sources = Sources::parse(
        [
            "--antigravity",
            "tests/fixtures/antigravity-cli",
            "--claude",
            "tests/fixtures/claude",
        ]
        .into_iter()
        .map(String::from),
    )
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, _| {
            for harness in [Harness::Claude, Harness::Antigravity] {
                view.browser(harness)
                    .replace_library(sources.clone().load(harness));
            }
        });
        window.render_frame(cx);
        open_recent(window, cx, "recent-antigravity", "Antigravity");
        assert_eq!(
            window.find("diff-status").label(),
            Some("Aucun diff lisible pour cette édition.")
        );
        click_label(window, "Statistiques", cx);
        window.click("compare-open", cx);
        window.press("end", cx);
        window.press("up", cx);
        window.press("space", cx);
        let rows = window
            .within("comparison-list")
            .find_all_by_role(Role::ListBoxOption);
        assert!(
            rows.iter().any(|r| r.selected() == Some(true)
                && r.label().unwrap().contains("Claude Code · shared"))
        );
        window.press("escape", cx);
        assert!(window.find("compare-clear").visible());
    })
    .unwrap();
}

// Ne jamais lancer la découverte ou écrire dans le cache de l'utilisateur.
fn fixture(
    window: &mut Window,
    cx: &mut App,
    appearance: Appearance,
    extra: usize,
) -> Entity<AgentReplay> {
    let sources = Sources::parse(
        [
            "--codex",
            "tests/fixtures/codex",
            "--copilot",
            "tests/fixtures/copilot",
            "--otel",
            "tests/fixtures/copilot/otel.jsonl",
        ]
        .into_iter()
        .map(String::from),
    )
    .unwrap();
    cx.new(|cx| {
        let mut view = AgentReplay::workspace(sources.clone(), appearance, window, cx);
        let mut library = sources.clone().load(Harness::Codex);
        for ix in 0..extra {
            let mut session = Session::default();
            session.id = format!("fixture-{ix}");
            library.sessions.push(session);
        }
        view.codex.replace_library(library);
        view.copilot.replace_library(sources.load(Harness::Copilot));
        view
    })
}

fn click_label(window: &mut Window, label: &str, cx: &mut App) {
    let center = window.find_by_label(label).bounds().center();
    window.pointer_down(center, MouseButton::Left, cx);
    window.pointer_up(center, MouseButton::Left, cx);
}

async fn open_fixture(
    cx: &mut TestAppContext,
    width: f32,
    height: f32,
    appearance: Appearance,
    extra: usize,
) -> (AnyWindowHandle, Entity<AgentReplay>) {
    cx.update(gpui_kit::init);
    cx.update(crate::ui::bind_keys);
    cx.update(|cx| {
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    Default::default(),
                    size(px(width), px(height)),
                ))),
                ..Default::default()
            },
            cx,
            move |window, cx| fixture(window, cx, appearance, extra),
        )
    })
    .await
    .unwrap()
}

#[gpui_kit::test]
async fn keyboard_navigation_and_selection_survive_virtualization(cx: &mut TestAppContext) {
    let (handle, view) = open_fixture(cx, 820., 480., Appearance::default(), 1000).await;
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("appearance", cx);
        assert_eq!(window.find("appearance").expanded(), Some(true));
        window.press("tab", cx);
        window.press("escape", cx);
        assert!(!view.read(cx).settings);
        assert_eq!(window.find("appearance").focused(), Some(true));
        window.press("shift-tab", cx);
        window.press("home", cx);
        window.press("enter", cx);
        assert!(view.read(cx).page == Page::Home);
        window.click("recent-codex", cx);
        assert_eq!(window.find("session-list").focused(), Some(true));
        assert_eq!(window.find_by_label("Modifications").selected(), Some(true));
        let current = view.read(cx).codex.change;
        assert_eq!(window.find("next").disabled(), Some(true));
        window.click("next", cx);
        assert_eq!(view.read(cx).codex.change, current);
        window.press("end", cx);
        assert_eq!(view.read(cx).codex.session, 1001);
        let rows = window.find_all_by_role(Role::ListBoxOption);
        assert!(rows.len() < 12);
        assert!(rows.iter().any(|r| r.visible()
            && r.selected() == Some(true)
            && r.label().unwrap().ends_with("fixture-999")));
        window.press("home", cx);
        assert_eq!(view.read(cx).codex.session, 0);
    })
    .unwrap();
    cx.simulate_window_resize(handle, size(px(1080.), px(620.)));
    cx.simulate_window_scale_factor_change(handle, 1.25);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        click_label(window, "Sous-agents (2)", cx);
        window.press("tab", cx);
        assert_eq!(window.find("agent-list").focused(), Some(true));
        window.press("end", cx);
        window.press("enter", cx);
        assert_eq!(view.read(cx).codex.agent, Some(1));
        window.click("agents-back", cx);
        assert_eq!(window.find("agent-list").focused(), Some(true));
        click_label(window, "Statistiques", cx);
        window.click("compare-open", cx);
        assert_eq!(window.find("comparison-list").focused(), Some(true));
        window.press("down", cx);
        window.press("space", cx);
        assert!(
            window
                .within("comparison-list")
                .find_all_by_role(Role::ListBoxOption)
                .iter()
                .any(|row| row.selected() == Some(true))
        );
        window.press("escape", cx);
        assert_eq!(window.find("compare-open").focused(), Some(true));
        assert_eq!(window.find("compare-open").label(), Some("Modifier…"));
        assert!(window.find("compare-clear").visible());
        window.press("escape", cx);
        assert_eq!(window.find("compare-open").label(), Some("Comparer…"));
        assert!(window.try_find("compare-clear").is_none());
    })
    .unwrap();
}

fn open_recent(window: &mut Window, cx: &mut App, recent: &'static str, page: &str) {
    click_label(window, "Accueil", cx);
    assert!(window.find(recent).visible());
    window.click(recent, cx);
    assert_eq!(window.find_by_label(page).selected(), Some(true));
    assert_eq!(window.find_by_label("Modifications").selected(), Some(true));
    assert_eq!(window.find("session-list").focused(), Some(true));
    assert_eq!(window.find("next").disabled(), Some(true));
}

#[gpui_kit::test]
async fn recent_sessions_open_their_diffs_and_restore_the_selected_tab(cx: &mut TestAppContext) {
    let (handle, _) = open_fixture(cx, 1080., 620., Appearance::default(), 0).await;
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find_by_label("Contexte").selected(), Some(true));
        assert!(window.find_by_label("Contexte du fil").visible());
        open_recent(window, cx, "recent-codex", "Codex");
    })
    .unwrap();

    // Laisser la lecture différée du journal se terminer avant d’inspecter le diff.
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find_by_label("Lignes du diff").visible());
        open_recent(window, cx, "recent-copilot", "Copilot CLI");
        // La création de tests.rs ne contient pas de diff, l’édition de prix.rs en a un.
        assert_eq!(
            window.find("diff-status").label(),
            Some("Aucun diff lisible pour cette édition.")
        );
        window.click("prev", cx);
        assert_eq!(window.find("prev").disabled(), Some(true));
    })
    .unwrap();

    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find_by_label("Lignes du diff").visible());
        window.click("next", cx);
        assert!(window.try_find_by_label("Lignes du diff").is_none());
        click_label(window, "Contexte", cx);
        click_label(window, "Codex", cx);
        assert_eq!(window.find_by_label("Modifications").selected(), Some(true));
        click_label(window, "Copilot CLI", cx);
        assert!(window.find_by_label("Contexte du fil").visible());
    })
    .unwrap();
}

const CLI: &str = include_str!("../../../tests/fixtures/codex/archived_sessions/rollout-cli.jsonl");

#[gpui_kit::test]
async fn refresh_follows_the_edit_and_drops_removed_comparisons(cx: &mut TestAppContext) {
    check_refresh(cx, CLI).await;
}

#[gpui_kit::test]
async fn refresh_distinguishes_edits_of_the_same_file_without_call_ids(cx: &mut TestAppContext) {
    check_refresh(cx, &CLI.replace(r#""call_id":"p1","#, "")).await;
}

async fn check_refresh(cx: &mut TestAppContext, original: &str) {
    use std::fs;

    let dir = crate::imports::Fixtures::new();
    let journal = dir.0.join("rollout-cli.jsonl");
    let other = dir.0.join("rollout-catalogue.jsonl");
    fs::write(&journal, original).unwrap();
    let mut sources =
        Sources::parse(["--codex".into(), dir.0.to_str().unwrap().into()].into_iter()).unwrap();
    sources.test_cache = Some(dir.0.join("cache"));
    let (handle, view) = open_fixture(cx, 1080., 620., Appearance::default(), 0).await;
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.sources = sources;
            for harness in Harness::ALL {
                let library = view.sources.clone().open(harness);
                view.browser(harness).replace_library(library);
            }
            view.selection_changed(cx);
        });
        window.render_frame(cx);
        open_recent(window, cx, "recent-codex", "Codex");
    })
    .unwrap();
    cx.run_until_parked();

    // Même nom de fichier et même taille de ligne, mais une autre édition en tête.
    let edit = original.lines().last().unwrap();
    let earlier = edit.replace("p1", "p0").replace("stock > 0", "stock > 2");
    fs::write(
        &journal,
        original.replace(edit, &format!("{earlier}\n{edit}")),
    )
    .unwrap();
    fs::copy("tests/fixtures/statistics/rollout-catalogue.jsonl", &other).unwrap();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find_by_label("Lignes du diff").visible());
        window.click("reload", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(view.read(cx).codex.session, 1);
        assert_eq!(view.read(cx).codex.change, 1);
        assert_ne!(window.find("prev").disabled(), Some(true));
        assert_eq!(window.find("next").disabled(), Some(true));
        assert!(window.find_by_label("Lignes du diff").visible());
        click_label(window, "Statistiques", cx);
        window.click("compare-open", cx);
        window.press("space", cx);
        window.press("escape", cx);
        assert!(window.find("compare-clear").visible());
        // Réduire le périmètre tout en laissant l'autre source sur le disque.
        view.update(cx, |view, _| {
            let mut limited =
                Sources::parse(["--codex".into(), journal.to_str().unwrap().into()].into_iter())
                    .unwrap();
            limited.test_cache = Some(dir.0.join("cache"));
            view.sources = limited;
        });
        window.click("reload", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("compare-clear").is_none());
        click_label(window, "Accueil", cx);
        assert_eq!(
            window.find("recent-codex").label(),
            Some("Ouvrir Codex · demo-terminal")
        );
        click_label(window, "Codex", cx);
        click_label(window, "Modifications", cx);
        assert_eq!(view.read(cx).codex.change, 1);
        fs::write(&journal, original.replace(edit, &earlier)).unwrap();
        window.click("reload", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find_by_label("Lignes du diff").is_none());
        assert_eq!(window.find_by_label("Contexte").selected(), Some(true));
    })
    .unwrap();
}

#[gpui_kit::test]
async fn compact_window_shows_theme_choices_and_switches_demo_snapshots(cx: &mut TestAppContext) {
    let appearance = Appearance {
        interface: 1,
        code: 2,
    };
    let (handle, _) = open_fixture(cx, 820., 480., appearance, 0).await;
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("appearance", cx);
        assert_eq!(window.find("interface-light").checked(), Some(true));
        assert_eq!(window.find("code-midnight").checked(), Some(true));
        window.click("close", cx);
        assert_eq!(window.find("appearance").expanded(), Some(false));
        assert_eq!(window.find("appearance").focused(), Some(true));

        click_label(window, "Démos", cx);
        assert_eq!(window.find_by_label("PY-1").selected(), Some(true));
        click_label(window, "PY-2", cx);
        assert!(window.find("PY-2").visible());
        click_label(window, "TypeScript", cx);
        assert_eq!(window.find_by_label("TS-1").selected(), Some(true));
        click_label(window, "TS-2", cx);
        assert!(window.find("TS-2").visible());
        assert!(window.find_by_label("Lignes du diff").visible());
        window.press("tab", cx);
        assert_eq!(window.find_by_label("Lignes du diff").focused(), Some(true));
        window.press("tab", cx);
        assert_eq!(window.find("TS-2").focused(), Some(true));
    })
    .unwrap();
}

#[gpui_kit::test]
async fn keyboard_scroll_and_empty_library_recovery(cx: &mut TestAppContext) {
    let (handle, view) = open_fixture(cx, 820., 480., Appearance::default(), 0).await;
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        click_label(window, "Statistiques", cx);
        window.press("tab", cx);
        assert_eq!(
            window.find_by_label("Statistiques du fil").focused(),
            Some(true)
        );
        window.press("pagedown", cx);
        assert!(!window.find("compare-open").visible());
        window.press("home", cx);
        assert!(window.find("compare-open").visible());

        // Simuler le chargement sans démarrer d’import ni écrire dans le cache.
        view.update(cx, |view, cx| {
            view.codex = super::Browser::new(Harness::Codex);
            view.codex.loading = true;
            cx.notify();
        });
        window.render_frame(cx);
        assert_eq!(
            window.find("library-status").label(),
            Some("Lecture des sessions Codex…")
        );
        click_label(window, "Accueil", cx);
        assert_eq!(window.find("reload-all").disabled(), Some(true));
        view.update(cx, |view, cx| {
            view.codex.replace_library(Default::default());
            cx.notify();
        });
        window.render_frame(cx);
        window.click("recent-codex", cx);
        assert!(window.try_find("session-list").is_none());
        assert!(
            window
                .find("library-status")
                .label()
                .unwrap()
                .contains("--codex")
        );
        assert!(window.find("reload").visible());
        window.press("tab", cx);
        assert_eq!(window.find("codex").focused(), Some(true));
    })
    .unwrap();
}
