use super::{AgentReplay, Harness, Session, Sources};
use crate::ui::{Appearance, Page};
use gpui_kit::{
    AnyWindowHandle, App, AppContext, Bounds, Entity, MouseButton, Role, TestAppContext, Window,
    WindowBounds, WindowOptions, px, size,
    test::{TestEventExt, TestQueryExt, TestWindowExt},
};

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
async fn home_and_session_list_use_the_same_time_zone(cx: &mut TestAppContext) {
    let (handle, view) = open_fixture(cx, 820., 480., Appearance::default(), 0).await;
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(view.read(cx).time_zone, jiff::tz::TimeZone::system());
        view.update(cx, |view, _| {
            view.time_zone = jiff::tz::TimeZone::get("Pacific/Kiritimati").unwrap();
        });
        window.render_frame(cx);
        click_label(window, "Accueil", cx);
        assert!(
            window
                .find("cache-status")
                .label()
                .unwrap()
                .ends_with(" · Pacific/Kiritimati")
        );
        window.click("recent-codex", cx);
        // La dernière activité du sous-agent à 14 h 05 UTC tombe le lendemain.
        let rows = window.find_all_by_role(Role::ListBoxOption);
        assert!(rows.iter().any(|row| {
            row.selected() == Some(true)
                && row
                    .label()
                    .unwrap()
                    .contains("11 déc. 2026 04:05 Pacific/Kiritimati")
        }));
    })
    .unwrap();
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

fn open_review(window: &mut Window, cx: &mut App, report: Option<&str>) {
    window.render_frame(cx);
    open_recent(window, cx, "recent-copilot", "Copilot CLI");
    window.click("review", cx);
    window.click("rules-path", cx);
    window.input("tests/fixtures/review/AGENTS.md", cx);
    if let Some(path) = report {
        window.click("report-path", cx);
        window.input(path, cx);
    }
    window.click("review-load", cx);
}

#[gpui_kit::test]
async fn local_rules_offer_a_criterion_without_claiming_execution(cx: &mut TestAppContext) {
    let (handle, _) = open_fixture(cx, 820., 480., Appearance::default(), 0).await;
    cx.update_window(handle, |_, window, cx| open_review(window, cx, None))
        .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find_by_label("AGENTS.md:3").visible());
        assert_eq!(
            window.find("current-checks").label(),
            Some("Aucun résultat")
        );
        let proposal = window.find("proposal");
        let proposal = proposal.label().unwrap();
        for expected in [
            "Analyse statique",
            "domaine",
            "infrastructure",
            "OrderRepository",
            "SQLite",
        ] {
            assert!(proposal.contains(expected), "{proposal}");
        }
        window.click("rule-next", cx);
        assert!(window.find_by_label("AGENTS.md:4").visible());
        assert!(
            window
                .find("proposal")
                .label()
                .unwrap()
                .contains("À apprécier")
        );
        window.click("review", cx);
        assert!(window.find("next").disabled().unwrap());
    })
    .unwrap();
}

#[gpui_kit::test]
async fn maintainer_can_define_a_lint_rule_without_running_it(cx: &mut TestAppContext) {
    let (handle, _) = open_fixture(cx, 1080., 620., Appearance::default(), 0).await;
    cx.update_window(handle, |_, window, cx| open_review(window, cx, None))
        .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("rule-next", cx);
        window.click("propose", cx);
        click_label(window, "Lint", cx);
        window.click("proposal-add", cx);
        assert!(window.find("proposal-error").visible());
        for (field, text) in [
            ("proposal-id", "longueur"),
            ("proposal-tool", "Linter du projet"),
            ("proposal-criterion", "Limiter les fonctions à 40 lignes"),
            ("proposal-example", "Une fonction de 35 lignes"),
            ("proposal-violation", "Une fonction de 55 lignes"),
        ] {
            window.click(field, cx);
            window.input(text, cx);
        }
        window.click("proposal-add", cx);
        let proposal = window.find("proposal");
        let text = proposal.label().unwrap();
        for expected in [
            "Règle de lint",
            "Linter du projet",
            "40 lignes",
            "35 lignes",
            "55 lignes",
        ] {
            assert!(text.contains(expected), "{text}");
        }
        assert_eq!(
            window.find("current-checks").label(),
            Some("longueur · Absent")
        );
        window.click("rule-prev", cx);
        assert_eq!(
            window.find("current-checks").label(),
            Some("Aucun résultat")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
async fn checks_follow_the_edit_in_both_directions(cx: &mut TestAppContext) {
    let (handle, _) = open_fixture(cx, 1080., 620., Appearance::default(), 0).await;
    cx.update_window(handle, |_, window, cx| {
        open_review(window, cx, Some("tests/fixtures/review/report.jsonl"));
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("current-checks").label(),
            Some("lint · Sauté\nunitaires · Échoué")
        );
        assert_eq!(
            window.find("prior-checks").label(),
            Some("v1 · frontières · Réussi")
        );
        window.click("prev", cx);
        assert_eq!(
            window.find("prior-checks").label(),
            Some("Aucun contrôle antérieur")
        );
        assert_eq!(
            window.find("current-checks").label(),
            Some("frontières · Réussi")
        );
        assert_eq!(
            window.find("transmission").label(),
            Some("Transmission inconnue")
        );
        assert_eq!(
            window.find("compliance").label(),
            Some("Conformité non évaluée")
        );
        window.click("rule-next", cx);
        assert_eq!(
            window.find("current-checks").label(),
            Some("Aucun résultat")
        );
        window.click("next", cx);
        assert_eq!(
            window.find("prior-checks").label(),
            Some("Aucun contrôle antérieur")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
async fn review_keeps_independent_proofs_and_flags_conflicts(cx: &mut TestAppContext) {
    let dir = crate::imports::Fixtures::new();
    let report = dir.0.join("mixed.jsonl");
    let mut bytes = vec![0xff, b'\n'];
    bytes.extend_from_slice(include_bytes!("../../../tests/fixtures/review/mixed.jsonl"));
    std::fs::write(&report, bytes).unwrap();
    let (handle, _) = open_fixture(cx, 1080., 620., Appearance::default(), 0).await;
    cx.update_window(handle, |_, window, cx| {
        open_review(window, cx, report.to_str());
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("report-warning").is_some());
        assert_eq!(
            window.find("current-checks").label(),
            Some("lint · Contradictoire\ntypes · Réussi")
        );
        assert_eq!(
            window.find("transmission").label(),
            Some("Transmission inconnue")
        );
        assert_eq!(
            window.find("compliance").label(),
            Some("Conformité non évaluée")
        );
        window.click("prev", cx);
        assert_eq!(
            window.find("transmission").label(),
            Some("Règle transmise · Événement 10")
        );
        assert_eq!(
            window.find("compliance").label(),
            Some("Conforme · Le calcul reste dans le domaine.")
        );
        assert_eq!(
            window.find("current-checks").label(),
            Some("Aucun résultat")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
async fn conflicting_bindings_never_validate_an_edit_or_its_parent(cx: &mut TestAppContext) {
    let (handle, _) = open_fixture(cx, 1080., 620., Appearance::default(), 0).await;
    cx.update_window(handle, |_, window, cx| {
        open_review(window, cx, Some("tests/fixtures/review/ambiguous.jsonl"));
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("current-checks").label(),
            Some("Aucun résultat")
        );
        assert_eq!(
            window.find("prior-checks").label(),
            Some("v1 · imports · Réussi")
        );
        assert!(window.try_find("binding-warning").is_some());
        open_recent(window, cx, "recent-codex", "Codex");
        window.click("review", cx);
        assert_eq!(
            window.find("current-checks").label(),
            Some("Aucun résultat")
        );
        click_label(window, "Sous-agents (2)", cx);
        click_label(window, "Ouvrir le sous-agent Calcul · demo-calcul", cx);
        click_label(window, "Modifications", cx);
        assert!(window.try_find("binding-warning").is_some());
        assert_eq!(
            window.find("current-checks").label(),
            Some("Aucun résultat")
        );
        window.click("agents-back", cx);
        click_label(window, "Ouvrir le sous-agent Tests · demo-tests", cx);
        click_label(window, "Modifications", cx);
        assert_eq!(
            window.find("current-checks").label(),
            Some("imports · Réussi")
        );
        window.click("agents-back", cx);
        click_label(window, "Modifications", cx);
        assert_eq!(
            window.find("current-checks").label(),
            Some("Aucun résultat")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
async fn declared_ci_step_stays_a_proposal_until_attested(cx: &mut TestAppContext) {
    let (handle, _) = open_fixture(cx, 1080., 620., Appearance::default(), 0).await;
    cx.update_window(handle, |_, window, cx| {
        open_review(window, cx, Some("tests/fixtures/review/proposal.jsonl"));
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("report-warning").is_none());
        assert!(
            window
                .find("proposal")
                .label()
                .unwrap()
                .contains("Étape de CI · Vérification des imports")
        );
        assert_eq!(
            window.find("current-checks").label(),
            Some("architecture-ci · Absent")
        );
        window.click("prev", cx);
        assert_eq!(
            window.find("current-checks").label(),
            Some("architecture-ci · Absent")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
async fn unreadable_report_keeps_the_last_review_outside_the_session_cache(
    cx: &mut TestAppContext,
) {
    let dir = crate::imports::Fixtures::new();
    let cache = dir.0.join("cache");
    let (handle, view) = open_fixture(cx, 1080., 620., Appearance::default(), 0).await;
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, _| view.sources.test_cache = Some(cache.clone()));
        open_review(window, cx, Some("tests/fixtures/review/report.jsonl"));
    })
    .unwrap();
    cx.run_until_parked();
    assert!(!cache.exists());
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("report-path", cx);
        window.press("end", cx);
        window.input(".missing", cx);
        window.press("tab", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window
                .find("review-error")
                .label()
                .unwrap()
                .contains("Revue précédente conservée")
        );
        assert_eq!(
            window.find("current-checks").label(),
            Some("lint · Sauté\nunitaires · Échoué")
        );
        window.click("review", cx);
        assert!(
            window
                .find("review-summary")
                .label()
                .unwrap()
                .contains("AGENTS.md:3")
        );
        window.click("reload", cx);
    })
    .unwrap();
    cx.run_until_parked();
    let index = std::fs::read_to_string(cache.join("copilot-v1.json")).unwrap();
    for private in [
        "AGENTS.md",
        "frontières",
        "unitaires",
        "cœur métier",
        "report.jsonl",
    ] {
        assert!(!index.contains(private));
    }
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
        assert_eq!(window.find("demo-result").label(), Some("Réussi"));
        assert!(window.try_find("demo-history").is_none());
        click_label(window, "PY-2", cx);
        assert!(window.find("PY-2").visible());
        assert_eq!(window.find("demo-result").label(), Some("Aucun"));
        assert_eq!(window.find("demo-history").label(), Some("PY-1 · Réussi"));
        click_label(window, "TypeScript", cx);
        assert_eq!(window.find_by_label("TS-1").selected(), Some(true));
        assert_eq!(window.find("demo-result").label(), Some("Sauté"));
        assert!(window.try_find("demo-history").is_none());
        click_label(window, "TS-2", cx);
        assert!(window.find("TS-2").visible());
        assert_eq!(window.find("demo-result").label(), Some("Échoué"));
        assert_eq!(window.find("demo-history").label(), Some("TS-1 · Sauté"));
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
