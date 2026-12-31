use super::{AgentReplay, Harness, Session, Sources};
use crate::ui::{Appearance, Page};
use gpui_kit::{
    AnyWindowHandle, App, AppContext, Bounds, Entity, MouseButton, Role, TestAppContext, Window,
    WindowBounds, WindowOptions, px, size,
    test::{TestEventExt, TestQueryExt, TestWindowExt},
};

async fn open_context(cx: &mut TestAppContext, interface: usize, path: &str) -> AnyWindowHandle {
    let appearance = Appearance {
        interface,
        code: interface,
    };
    let (handle, view) = open_fixture(cx, 820., 480., appearance, 0).await;
    let sources = Sources::parse(["--copilot", path].map(String::from).into_iter()).unwrap();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |v, _| {
            v.time_zone = jiff::tz::TimeZone::UTC;
            v.copilot.replace_library(sources.load(Harness::Copilot))
        });
        window.render_frame(cx);
        click_label(window, "Accueil", cx);
        window.click("timeline-copilot", cx);
    })
    .unwrap();
    cx.run_until_parked();
    handle
}

fn activate(window: &mut Window, cx: &mut App, mouse: bool, id: &'static str) {
    if mouse {
        window.click(id, cx);
    } else {
        for _ in 0..32 {
            if window.find(id).focused() == Some(true) {
                break;
            }
            window.press("tab", cx);
        }
        assert_eq!(window.find(id).focused(), Some(true), "{id}");
        window.press("enter", cx);
    }
}

#[gpui_kit::test]
async fn context_tracks_the_last_observation_not_consumption(cx: &mut TestAppContext) {
    for (interface, mouse) in [(0, true), (1, false), (0, false), (1, true)] {
        let handle = open_context(cx, interface, "tests/fixtures/context/events.jsonl").await;
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("context-current").is_none());
            if mouse {
                window.click("timeline-expand", cx);
            } else {
                window.press("d", cx);
            }
            assert!(
                window
                    .find("context-current")
                    .label()
                    .unwrap()
                    .contains("inconnue")
            );
            for _ in 0..2 {
                if mouse {
                    window.click("timeline-next", cx);
                } else {
                    window.press("right", cx);
                }
            }
            let current = window.find("context-current").label().unwrap().to_owned();
            assert!(
                current.contains("10:00") && current.contains("85 000") && current.contains("85 %"),
                "{current}"
            );
            if mouse {
                window.click("context-show", cx);
            } else {
                window.press("i", cx);
            }
            let balance = window.find("context-balance").label().unwrap().to_owned();
            assert!(
                balance.contains("25 000 non attribués") && balance.contains("15 000 disponibles"),
                "{balance}"
            );
        })
        .unwrap();
    }
}

#[gpui_kit::test]
async fn context_explores_sources_and_returns_to_the_same_observation(cx: &mut TestAppContext) {
    for (interface, mouse) in [(0, true), (1, false), (0, false), (1, true)] {
        let handle = open_context(cx, interface, "tests/fixtures/context/events.jsonl").await;
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let go = |window: &mut Window, cx: &mut App, id: &'static str, key: &str| {
                if mouse {
                    window.click(id, cx);
                } else {
                    window.press(key, cx);
                }
            };
            go(window, cx, "context-show", "i");
            for _ in 0..4 {
                go(window, cx, "context-next", "right");
            }
            assert!(
                window
                    .find("context-current")
                    .label()
                    .unwrap()
                    .contains("inconnue")
            );
            for _ in 0..2 {
                go(window, cx, "context-next", "right");
            }
            let zero = window.find("context-current").label().unwrap().to_string();
            assert!(
                zero.contains("0 tokens observés") && !zero.contains('%'),
                "{zero}"
            );
            for _ in 0..9 {
                go(window, cx, "context-next", "right");
            }
            let before = window.find("context-current").label().unwrap().to_string();
            assert!(
                before.contains("10:00:14")
                    && before.contains("500 tokens")
                    && !before.contains('%')
            );
            assert!(
                window
                    .find("context-initial")
                    .label()
                    .unwrap()
                    .contains("Pic observé du fil · 85 000")
            );
            go(window, cx, "category-Skill", "enter");
            let parts = window.find("context-coverage").label().unwrap().to_string();
            assert!(
                parts.contains("400")
                    && parts.contains("partiel")
                    && parts.contains("3 contributions"),
                "{parts}"
            );
            assert!(
                window
                    .find("source-Skill-12-12")
                    .label()
                    .unwrap()
                    .contains("3 estimés")
            );
            assert!(
                window
                    .find("source-Skill-14-14")
                    .label()
                    .unwrap()
                    .contains("inconnu")
            );
            go(window, cx, "source-Skill-13-13", "enter");
            let source = window.find("timeline-summary").label().unwrap().to_string();
            assert!(
                source.contains("10:00:12") && source.contains("revision"),
                "{source}"
            );
            go(window, cx, "context-back", "escape");
            assert_eq!(
                window.find("context-current").label(),
                Some(before.as_str())
            );
            go(window, cx, "context-start", "home");
            assert!(
                window
                    .find("context-current")
                    .label()
                    .unwrap()
                    .contains("10:00:01")
            );
            assert!(
                window
                    .find("category-Conversation")
                    .label()
                    .unwrap()
                    .contains("48 000")
            );
        })
        .unwrap();
    }
}

#[gpui_kit::test]
async fn context_compaction_keeps_turns_and_the_matching_edit(cx: &mut TestAppContext) {
    for (interface, mouse) in [(0, true), (1, false), (0, false), (1, true)] {
        let handle = open_context(cx, interface, "tests/fixtures/analysis/events.jsonl").await;
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            if mouse {
                window.click("context-show", cx);
            } else {
                window.press("i", cx);
            }
            activate(window, cx, mouse, "context-compaction");
            let pair = window.find("context-pair").label().unwrap().to_string();
            assert!(
                pair.contains("10 000") && pair.contains("6 000") && pair.contains("1 tour"),
                "{pair}"
            );
            let observations = window
                .find("context-observations")
                .label()
                .unwrap()
                .to_string();
            assert!(
                observations.contains("Erreurs · 1 → 0") && observations.contains("perte inconnue"),
                "{observations}"
            );
            activate(window, cx, mouse, "context-rules");
            assert_eq!(window.find("review").label(), Some("Voir le diff"));
            assert_eq!(window.find("next").disabled(), Some(true));
            assert_ne!(window.find("prev").disabled(), Some(true));
            if mouse {
                window.click("timeline-back", cx);
            } else {
                window.press("escape", cx);
            }
            assert_eq!(window.find("context-pair").label(), Some(pair.as_str()));
            activate(window, cx, mouse, "context-compaction");
            let last = window.find("context-pair").label().unwrap().to_string();
            assert!(last.contains("Après inconnu"), "{last}");
            assert!(window.try_find("context-rules").is_none());
        })
        .unwrap();
    }
}

async fn open_audit(cx: &mut TestAppContext, mouse: bool) -> (AnyWindowHandle, String) {
    let handle = open_context(cx, 0, "tests/fixtures/audit/events.jsonl").await;
    let before = cx
        .update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            if mouse {
                window.click("context-show", cx);
            } else {
                window.press("i", cx);
            }
            activate(window, cx, mouse, "context-compaction");
            let cursor = window.find("context-cursor").label().unwrap().to_owned();
            activate(window, cx, mouse, "context-rules");
            if mouse {
                window.click("rules-path", cx);
            } else {
                for _ in 0..32 {
                    if window.find("review-load").focused() == Some(true) {
                        break;
                    }
                    window.press("tab", cx);
                }
                assert_eq!(window.find("review-load").focused(), Some(true));
                window.press("shift-tab", cx);
                window.press("shift-tab", cx);
            }
            window.input("tests/fixtures/audit/AGENTS.md", cx);
            window.press("tab", cx);
            window.input("tests/fixtures/audit/report.jsonl", cx);
            activate(window, cx, mouse, "review-load");
            cursor
        })
        .unwrap();
    cx.run_until_parked();
    (handle, before)
}

#[gpui_kit::test]
async fn audit_follows_the_edit_across_compaction_and_back(cx: &mut TestAppContext) {
    for mouse in [true, false] {
        let (handle, before) = open_audit(cx, mouse).await;
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(
                window.find("transmission").label(),
                Some("Transmission inconnue")
            );
            assert_eq!(
                window.find("compliance").label(),
                Some("Conformité non évaluée")
            );
            assert_eq!(
                window.find("current-checks").label(),
                Some("Aucun résultat")
            );
            assert_eq!(
                window.find("prior-checks").label(),
                Some("v1 · manifeste · Réussi")
            );
            assert!(window.try_find("audit-evidence").is_none());
            activate(window, cx, mouse, "audit-toggle");
            let evidence = window.find("audit-evidence").label().unwrap().to_owned();
            for expected in [
                "Cargo.toml:3",
                "Cargo.toml:4 · [dependencies] · +transfert",
                "exemple",
                "Accord non documenté",
                "v2",
            ] {
                assert!(evidence.contains(expected), "{evidence}");
            }
            let link = window.find("audit-check-0").label().unwrap().to_owned();
            for expected in ["v1", "avant", "manifeste", "Événement 3"] {
                assert!(link.contains(expected), "{link}");
            }
            assert!(
                window
                    .find("applicability")
                    .label()
                    .unwrap()
                    .contains("Violation potentielle")
            );
            activate(window, cx, mouse, "rule-next");
            assert_eq!(window.find("applicability").label(), Some("À apprécier"));
            assert_eq!(
                window.find("transmission").label(),
                Some("Règle transmise · Événement 8")
            );
            assert_eq!(
                window.find("compliance").label(),
                Some("Conformité non évaluée")
            );
            activate(window, cx, mouse, "rule-prev");
            if mouse {
                window.click("prev", cx);
            } else {
                activate(window, cx, false, "audit-check-0");
            }
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(
                window.find("transmission").label(),
                Some("Règle transmise · Événement 3")
            );
            assert_eq!(
                window.find("compliance").label(),
                Some("Conforme · Seule la version change.")
            );
            assert_eq!(
                window.find("current-checks").label(),
                Some("manifeste · Réussi")
            );
            let evidence = window.find("audit-evidence").label().unwrap().to_owned();
            assert!(evidence.contains("lignes 1, 2, 3") && !evidence.contains("+outil"));
            if mouse {
                window.click("timeline-back", cx);
            } else {
                window.press("escape", cx);
            }
            assert_eq!(window.find("context-cursor").label(), Some(before.as_str()));
        })
        .unwrap();
    }
}

#[gpui_kit::test]
async fn audit_counts_documented_violations_and_keeps_exceptions_open(cx: &mut TestAppContext) {
    let (handle, _) = open_audit(cx, true).await;
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("rule-next", cx);
        window.click("rule-next", cx);
        window.click("audit-toggle", cx);
        let report = window.find("recurrences").label().unwrap().to_owned();
        for expected in ["/demo/atelier", "Récidives documentées · 1", "v1", "v2"] {
            assert!(report.contains(expected), "{report}");
        }
        window.click("prev", cx);
        let report = window.find("recurrences").label().unwrap().to_owned();
        assert!(report.contains("Récidives documentées · 0") && !report.contains("v2"));
        window.click("next", cx);
        window.click("rule-next", cx);
        assert!(
            window
                .find("rule-comparison")
                .label()
                .unwrap()
                .contains("skill")
        );
        window.click("rule-next", cx);
        window.click("rule-next", cx);
        assert!(
            window
                .find("rule-comparison")
                .label()
                .unwrap()
                .contains("hook")
        );
        window.click("rule-next", cx);
        window.click("rule-next", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("applicability").label(),
            Some("Applicabilité indéterminée")
        );
        assert!(
            window
                .find("audit-evidence")
                .label()
                .unwrap()
                .contains("exception à vérifier")
        );
        assert_eq!(
            window.find("compliance").label(),
            Some("Conformité non évaluée")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
async fn optimisation_counts_only_documented_loads_in_the_selected_project(
    cx: &mut TestAppContext,
) {
    let dir = crate::imports::Fixtures::new();
    let mut args = Vec::new();
    for i in 0..5 {
        let path = dir.0.join(format!("session-{i}.jsonl"));
        let root = if i == 4 { "/b/atelier" } else { "/a/atelier" };
        let mut lines = vec![
            serde_json::json!({"type":"session.start","timestamp":"2026-12-10T09:00:00Z","data":{"sessionId":format!("s{i}"),"cwd":root}}),
        ];
        if i != 3 {
            lines.push(serde_json::json!({"type":"session.mcp_server_tools_loaded","data":{"serverName":"catalogue","tokenCount":300}}));
        }
        if i == 0 {
            lines.push(serde_json::json!({"type":"tool.execution_start","data":{"toolCallId":"a","mcpServerName":"catalogue","toolName":"search"}}));
            lines.push(serde_json::json!({"type":"tool.execution_complete","data":{"toolCallId":"a","success":true}}));
        }
        let body = lines
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n");
        std::fs::write(&path, body).unwrap();
        args.extend(["--copilot".into(), path.display().to_string()]);
    }
    let library = Sources::parse(args.into_iter())
        .unwrap()
        .load(Harness::Copilot);
    let (handle, view) = open_fixture(cx, 1080., 720., Appearance::default(), 0).await;
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |v, _| {
            v.time_zone = jiff::tz::TimeZone::UTC;
            v.copilot.replace_library(library);
        });
        window.render_frame(cx);
        click_label(window, "Optimisation", cx);
    })
    .unwrap();
    filter_copilot_day(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("projects-count").label(), Some("Sessions (4)"));
        window.click("optimisation-run", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let group = window.find("optimisation-group-0");
        assert!(group.label().unwrap().contains("1 sur 3"));
        window.click("optimisation-group-0", cx);
        let potential = window.find("optimisation-potential");
        let label = potential.label().unwrap();
        assert!(
            label.contains("600 tokens") && label.contains("300 + 300"),
            "{label}"
        );
        assert!(window.try_find("optimisation-session-2").is_some());
        assert!(window.try_find("optimisation-session-3").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
async fn optimisation_returns_from_a_child_failure_and_invalidates_changed_period(
    cx: &mut TestAppContext,
) {
    let dir = crate::imports::Fixtures::new();
    let path = dir.0.join("optimisation.jsonl");
    let log = r#"{"type":"session.start","timestamp":"2026-12-10T09:00:00Z","data":{"sessionId":"optimisation-fictive"}}
{"type":"user.message","timestamp":"2026-12-10T09:00:01Z","data":{"content":"Vérifie le catalogue."}}
{"type":"assistant.turn_start","timestamp":"2026-12-10T09:00:02Z","data":{"turnId":"parent"}}
{"type":"tool.execution_start","timestamp":"2026-12-10T09:00:03Z","agentId":"agent-fictif","data":{"toolCallId":"appel-fictif","toolName":"catalogue.search","mcpServerName":"catalogue","mcpToolName":"search","arguments":{"query":"exemple"}}}
{"type":"tool.execution_complete","timestamp":"2026-12-10T09:00:04Z","agentId":"agent-fictif","data":{"toolCallId":"appel-fictif","success":false,"error":{"code":"ETIMEDOUT","message":"Délai fictif dépassé"}}}
{"type":"assistant.turn_end","timestamp":"2026-12-10T09:00:05Z","data":{"turnId":"parent"}}"#;
    std::fs::write(&path, log).unwrap();
    let sources =
        Sources::parse(["--copilot".into(), path.display().to_string()].into_iter()).unwrap();
    for (interface, mouse) in [(0, true), (1, false)] {
        let appearance = Appearance {
            interface,
            code: interface,
        };
        let (handle, view) = open_fixture(cx, 1080., 680., appearance, 0).await;
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |v, _| {
                v.time_zone = jiff::tz::TimeZone::UTC;
                v.copilot
                    .replace_library(sources.clone().load(Harness::Copilot));
            });
            window.render_frame(cx);
            click_label(window, "Optimisation", cx);
            for input in ["projects-from", "projects-until"] {
                window.click(input, cx);
                window.input("2026-12-10", cx);
            }
            click_label(window, "Copilot", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("optimisation-run", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            activate(window, cx, mouse, "optimisation-group-0");
            activate(window, cx, mouse, "optimisation-session-0");
            activate(window, cx, mouse, "optimisation-proof-0");
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(view.read(cx).copilot.agent, Some(0));
            assert!(
                window
                    .find("timeline-summary")
                    .label()
                    .unwrap()
                    .contains("Délai fictif dépassé")
            );
            if mouse {
                window.click("search-back", cx);
            } else {
                window.press("escape", cx);
            }
            window.render_frame(cx);
            assert!(window.try_find("optimisation-summary").is_some());
            assert!(window.try_find("optimisation-proof-0").is_some());
            window.click("projects-clear", cx);
            assert!(window.try_find("optimisation-summary").is_none());
        })
        .unwrap();
        cx.run_until_parked();
    }
}

#[gpui_kit::test]
async fn history_groups_and_expands_without_moving_the_cursor(cx: &mut TestAppContext) {
    let dir = crate::imports::Fixtures::new();
    let path = dir.0.join("events.jsonl");
    let mut log = String::new();
    let mut push = |kind: &str, data: serde_json::Value| {
        log.push_str(
            &serde_json::json!({"type":kind,"timestamp":"2026-10-25T00:30:00Z","data":data})
                .to_string(),
        );
        log.push('\n');
    };
    use serde_json::json;
    push("session.start", json!({"sessionId":"exemple"}));
    push(
        "user.message",
        json!({"content":"Compare le filtre. ".repeat(30)}),
    );
    push("assistant.turn_start", json!({"turnId":"t"}));
    push(
        "assistant.message",
        json!({"content":"Je consulte le fichier."}),
    );
    for (i, name) in ["view", "view", "grep", "view", "bash", "view"]
        .into_iter()
        .enumerate()
    {
        push(
            "tool.execution_start",
            json!({"toolCallId":i.to_string(),"toolName":name,"arguments":{"path":"prix.rs"}}),
        );
        push(
            "tool.execution_complete",
            json!({"toolCallId":i.to_string(),"success":true}),
        );
    }
    push(
        "assistant.message",
        json!({"content":"Le filtre est corrigé. ".repeat(35)}),
    );
    push("assistant.turn_end", json!({"turnId":"t"}));
    std::fs::write(&path, log).unwrap();
    for (interface, mouse) in [(0, true), (1, false)] {
        let handle = open_context(cx, interface, path.to_str().unwrap()).await;
        cx.update_window(handle, |_, window, cx| {
            cx.set_reduce_motion(!mouse);
            window.render_frame(cx);
            let group = window.find("exchange-1");
            assert_eq!(group.expanded(), Some(false));
            assert!(
                group
                    .label()
                    .unwrap()
                    .contains("4 lectures · 1 recherche · 1 commande"),
                "{:?}",
                group.label()
            );
            assert!(window.try_find("category-4").is_none());
            let date = window.find("timeline-summary").label().unwrap().to_owned();
            assert!(date.starts_with("25 oct. 2026 · "), "{date}");
            assert!(!date.contains("00:30") && !date.contains("+00:00"));
            let short = window.find("history-1").bounds().size.height;
            assert_eq!(short, px(66.));
            activate(window, cx, mouse, "exchange-1");
            assert_eq!(
                window.find("exchange-1").expanded(),
                Some(true),
                "souris {mouse}"
            );
            if mouse {
                window.click("message-1", cx);
                assert!(window.find("history-1").bounds().size.height > short);
                window.click("message-1", cx);
            }
            window.click("timeline-next", cx);
            assert!(
                window
                    .find("timeline-summary")
                    .label()
                    .unwrap()
                    .contains("Votre demande")
            );
            for _ in 0..3 {
                window.press("right", cx);
            }
            assert!(
                window
                    .find("category-4")
                    .label()
                    .unwrap()
                    .contains("4 lectures · 1 fichier")
            );
            assert_eq!(window.find("history-4").selected(), Some(true));
            window.press("end", cx);
            window.press("left", cx);
            let answer = window.find("history-16");
            assert!(
                answer
                    .label()
                    .unwrap()
                    .starts_with("Copilot CLI · Le filtre est corrigé")
            );
            assert_eq!(answer.bounds().size.height, px(86.));
            activate(window, cx, mouse, "message-16");
            assert!(window.find("history-16").bounds().size.height > px(86.));
        })
        .unwrap();
    }
}

#[gpui_kit::test]
async fn history_categories_preserve_detailed_groups_and_hover_only_previews(
    cx: &mut TestAppContext,
) {
    let dir = crate::imports::Fixtures::new();
    let path = dir.0.join("events.jsonl");
    std::fs::write(&path,r#"{"type":"session.start","timestamp":"2026-12-10T09:00:00Z","data":{"sessionId":"quatre"}}
{"type":"user.message","timestamp":"2026-12-10T09:00:00Z","data":{"content":"Analyse."}}
{"type":"tool.execution_start","timestamp":"2026-12-10T09:00:01Z","data":{"toolCallId":"a","toolName":"view","arguments":{"path":"a.rs"}}}
{"type":"tool.execution_start","timestamp":"2026-12-10T09:00:01Z","data":{"toolCallId":"b","toolName":"grep"}}
{"type":"tool.execution_start","timestamp":"2026-12-10T09:00:01Z","data":{"toolCallId":"c","toolName":"view"}}
{"type":"tool.execution_start","timestamp":"2026-12-10T09:00:01Z","data":{"toolCallId":"d","toolName":"bash"}}
{"type":"assistant.message","timestamp":"2026-12-10T09:00:01Z","data":{"content":"En cours","phase":"commentary"}}"#).unwrap();
    let handle = open_context(cx, 1, path.to_str().unwrap()).await;
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("exchange-1").expanded(), Some(false));
        assert!(
            window
                .find("exchange-1")
                .label()
                .unwrap()
                .contains("2 lectures · 1 recherche · 1 commande")
        );
        assert!(window.try_find("history-2").is_none());
        window.click("detail-mode", cx);
        window.click("timeline-expand", cx);
        assert_eq!(window.find("exchange-1").expanded(), Some(true));
        assert!(
            window
                .find("exchange-1")
                .label()
                .unwrap()
                .contains("4 groupes")
        );
        window.click("detail-mode", cx);
        window.click("exchange-1", cx);
        window.click("category-2", cx);
        let before = window.find("history-1").bounds();
        window.hover("history-2", cx);
        assert!(
            window
                .find("timeline-summary")
                .label()
                .unwrap()
                .contains("a.rs")
        );
        assert_eq!(window.find("history-1").bounds(), before);
        assert_eq!(window.find("history-2").selected(), Some(false));
        window.click("timeline-next", cx);
        assert_eq!(window.find("history-1").selected(), Some(true));
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("tab", cx);
        for _ in 0..28 {
            if window.find("history-2").focused() == Some(true) {
                break;
            }
            window.press("tab", cx);
        }
        assert_eq!(window.find("history-2").focused(), Some(true));
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window
                .find("timeline-summary")
                .label()
                .unwrap()
                .contains("a.rs")
        );
        assert_eq!(window.find("history-1").selected(), Some(true));
        window.press("end", cx);
        assert!(
            window
                .find("history-6")
                .label()
                .unwrap()
                .contains("En cours")
        );
        assert_eq!(window.find("messages-1").expanded(), Some(true));
        window.click("messages-1", cx);
        assert_eq!(window.find("messages-1").expanded(), Some(false));
        assert!(window.try_find("history-6").is_none());
        window.click("messages-1", cx);
        assert!(window.find("history-6").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
async fn history_groups_distinct_failures_per_exchange_and_keeps_blocked_actions_visible(
    cx: &mut TestAppContext,
) {
    let dir = crate::imports::Fixtures::new();
    let path = dir.0.join("events.jsonl");
    let log = r#"{"type":"session.start","timestamp":"2026-12-10T09:00:00Z","data":{"sessionId":"erreurs"}}
{"type":"user.message","timestamp":"2026-12-10T09:00:00Z","data":{"content":"Vérifie le prix."}}
{"type":"session.error","timestamp":"2026-12-10T09:00:01Z","data":{"error":"prix absent"}}
{"type":"permission.completed","timestamp":"2026-12-10T09:00:02Z","data":{"result":"denied","blocked":true}}
{"type":"session.error","timestamp":"2026-12-10T09:00:03Z","data":{"error":"devise absente"}}
{"type":"user.message","timestamp":"2026-12-10T09:00:04Z","data":{"content":"Relance."}}
{"type":"session.error","timestamp":"2026-12-10T09:00:05Z","data":{"error":"prix absent"}}"#;
    std::fs::write(&path, log).unwrap();
    let handle = open_context(cx, 0, path.to_str().unwrap()).await;
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("category-2").label(),
            Some("Déplier · 2 erreurs")
        );
        assert!(window.try_find("history-2").is_none());
        assert!(window.try_find("history-4").is_none());
        assert!(
            window
                .find("history-3")
                .label()
                .unwrap()
                .contains("permission refusée")
        );
        window.click("category-2", cx);
        assert!(
            window
                .find("history-2")
                .label()
                .unwrap()
                .contains("prix absent")
        );
        assert!(
            window
                .find("history-4")
                .label()
                .unwrap()
                .contains("devise absente")
        );
        assert_eq!(
            window.find("history-2").bounds().bottom(),
            window.find("history-4").bounds().top()
        );
        window.click("category-2", cx);
        window.click("timeline-next", cx);
        for _ in 0..3 {
            window.press("right", cx);
        }
        assert_eq!(window.find("history-4").selected(), Some(true));
        window.press("end", cx);
        assert_eq!(window.find("history-6").selected(), Some(true));
    })
    .unwrap();
}

#[gpui_kit::test]
async fn history_preserves_local_instants_and_the_period_after_a_diff(cx: &mut TestAppContext) {
    let dir = crate::imports::Fixtures::new();
    let path = dir.0.join("events.jsonl");
    let log = r#"{"type":"session.start","timestamp":"2026-10-24T21:59:00Z","data":{"sessionId":"horloge"}}
{"type":"user.message","timestamp":"2026-10-24T21:59:00Z","data":{"content":"Première demande"}}
{"type":"user.message","timestamp":"2026-10-25T00:50:00Z","data":{"content":"Corrige le filtre."}}
{"type":"assistant.turn_start","timestamp":"2026-10-25T00:50:00Z","data":{"turnId":"t"}}
{"type":"tool.execution_start","timestamp":"2026-10-25T00:59:00Z","data":{"toolCallId":"modif","toolName":"edit"}}
{"type":"tool.execution_complete","timestamp":"2026-10-25T01:00:00Z","data":{"toolCallId":"modif","success":true,"fileEdits":[{"path":"prix.rs"}],"result":{"detailedContent":"--- a/prix.rs\n+++ b/prix.rs\n@@ -1 +1 @@\n-0\n+1\n"}}}
{"type":"session.compaction_complete","timestamp":"2026-10-25T01:01:00Z","data":{"success":true}}
{"type":"assistant.message","timestamp":"2026-10-25T01:10:00Z","data":{"content":"Filtre corrigé."}}
{"type":"assistant.turn_end","timestamp":"2026-10-25T01:10:00Z","data":{"turnId":"t"}}"#;
    std::fs::write(&path, log).unwrap();
    let sources =
        Sources::parse(["--copilot".into(), path.display().to_string()].into_iter()).unwrap();
    let (handle, view) = open_fixture(cx, 820., 480., Appearance::default(), 0).await;
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |v, _| {
            v.time_zone = jiff::tz::TimeZone::get("Europe/Paris").unwrap();
            v.copilot.replace_library(sources.load(Harness::Copilot));
        });
        window.render_frame(cx);
        click_label(window, "Accueil", cx);
        window.click("timeline-copilot", cx);
    })
    .unwrap();
    cx.run_until_parked();
    let period = cx
        .update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(
                window
                    .find("history-day-2")
                    .label()
                    .unwrap()
                    .contains("25 oct.")
            );
            window.click("timeline-compaction", cx);
            let simple = window.find("timeline-summary").label().unwrap().to_owned();
            assert!(
                simple.starts_with("24 oct. 2026 · ") && simple.contains("02:01 · Compactage"),
                "{simple}"
            );
            window.click("detail-mode", cx);
            assert!(
                window
                    .find("timeline-summary")
                    .label()
                    .unwrap()
                    .contains("02:01:00 +01:00")
            );
            window.click("detail-mode", cx);
            window.click("timeline-compaction", cx);
            window.press("=", cx);
            for _ in 0..3 {
                window.press("left", cx);
            }
            window.press("space", cx);
            for _ in 0..3 {
                window.press("right", cx);
            }
            let period = window.find("timeline-period").label().unwrap().to_owned();
            assert!(
                period.contains("02:59:00 +02:00")
                    && period.contains("02:01:00 +01:00")
                    && period.contains("2 min 00 s"),
                "{period}"
            );
            assert!(
                window
                    .find("history-2")
                    .label()
                    .unwrap()
                    .contains("Avant la période")
            );
            assert!(window.try_find("history-7").is_none());
            let top = window.find("history-5").bounds().top();
            window.click("history-5", cx);
            (period, top)
        })
        .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find_by_label("Lignes du diff").visible());
        window.click("review", cx);
        assert_eq!(window.find("review").label(), Some("Voir le diff"));
        window.press("escape", cx);
        assert_eq!(
            window.find("timeline-period").label(),
            Some(period.0.as_str())
        );
        assert!(
            window
                .find("timeline-duration")
                .label()
                .unwrap()
                .contains("×2")
        );
        let edit = window.find("history-5");
        assert_eq!(edit.bounds().top(), period.1);
        assert_eq!(edit.focused(), Some(true));
        assert_eq!(edit.selected(), Some(true));
    })
    .unwrap();
}

#[gpui_kit::test]
async fn history_keeps_child_failures_and_manual_branches_separate(cx: &mut TestAppContext) {
    let dir = crate::imports::Fixtures::new();
    let path = dir.0.join("events.jsonl");
    std::fs::write(&path,r#"{"type":"session.start","timestamp":"2026-12-10T09:00:00Z","data":{"sessionId":"branches"}}
{"type":"assistant.turn_start","timestamp":"2026-12-10T09:00:01Z","agentId":"calcul","data":{"turnId":"a"}}
{"type":"assistant.turn_start","timestamp":"2026-12-10T09:00:01Z","agentId":"tests","data":{"turnId":"b"}}
{"type":"session.error","timestamp":"2026-12-10T09:00:02Z","agentId":"tests","data":{"error":"prix absent"}}
{"type":"assistant.turn_end","timestamp":"2026-12-10T09:00:03Z","agentId":"calcul","data":{"turnId":"a"}}
{"type":"assistant.turn_end","timestamp":"2026-12-10T09:00:03Z","agentId":"tests","data":{"turnId":"b"}}"#).unwrap();
    for (interface, mouse) in [(0, true), (1, false)] {
        let handle = open_context(cx, interface, path.to_str().unwrap()).await;
        cx.update_window(handle, |_, window, cx| {
            cx.set_reduce_motion(true);
            window.render_frame(cx);
            assert_eq!(window.find("branch-0").expanded(), Some(false));
            let second = window.find("branch-1");
            assert_eq!(second.expanded(), Some(false));
            assert!(
                second.label().unwrap().contains("1 erreur"),
                "{:?}",
                second.label()
            );
            assert!(
                window
                    .find("history-3")
                    .label()
                    .unwrap()
                    .contains("prix absent")
            );
            activate(window, cx, mouse, "branch-0");
            activate(window, cx, mouse, "history-3");
            assert!(
                window
                    .find("timeline-summary")
                    .label()
                    .unwrap()
                    .contains("Agent 2")
            );
            assert_eq!(window.find("history-3").selected(), Some(true));
            let p = crate::ui::Palette::current(cx);
            let point = window
                .find("history-3")
                .bounds()
                .center()
                .scale(window.scale_factor());
            assert!(
                window
                    .painted_quads()
                    .iter()
                    .any(|q| q.bounds.contains(&point)
                        && q.background.as_solid() == Some(p.selected))
            );
            window.press("escape", cx);
            assert_eq!(window.find("branch-0").expanded(), Some(true));
            assert_eq!(window.find("branch-1").expanded(), Some(true));
            window.click("detail-mode", cx);
            window.click("history-journal", cx);
            assert!(
                window
                    .find("history-3")
                    .label()
                    .unwrap()
                    .contains("session.error")
            );
            window.click("history-journal", cx);
            window.click("detail-mode", cx);
            assert_eq!(window.find("history-3").selected(), Some(true));
        })
        .unwrap();
    }
}

#[gpui_kit::test]
async fn history_technical_rows_are_opt_in_and_disappear_on_refresh(cx: &mut TestAppContext) {
    let dir = crate::imports::Fixtures::new();
    let path = dir.0.join("events.jsonl");
    let log = r#"{"type":"session.start","timestamp":"2026-10-25T00:00:00Z","data":{"sessionId":"inconnu"}}
{"type":"custom.event","id":"evt-42","timestamp":"2026-10-25T00:00:01Z","data":{"content":"contenu technique privé"}}"#;
    std::fs::write(&path, log).unwrap();
    let (handle, view) = open_fixture(cx, 820., 480., Appearance::default(), 0).await;
    let mut sources =
        Sources::parse(["--copilot".into(), path.display().to_string()].into_iter()).unwrap();
    sources.test_cache = Some(dir.0.join("cache"));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |v, _| {
            v.time_zone = jiff::tz::TimeZone::unknown();
            v.copilot
                .replace_library(sources.clone().load(Harness::Copilot));
            v.sources = sources;
        });
        window.render_frame(cx);
        click_label(window, "Accueil", cx);
        window.click("timeline-copilot", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("history-empty").visible());
        assert!(window.try_find("history-1").is_none());
        window.click("history-journal", cx);
        let label = window.find("history-1").label().unwrap().to_string();
        assert!(
            label.contains("custom.event") && label.contains("evt-42") && !label.contains("privé")
        );
        std::fs::write(
            &path,
            log.replace("custom.event", "user.message")
                .replace("contenu technique privé", "Marqueur de conversation fictif"),
        )
        .unwrap();
        window.click("reload", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window
                .find("history-1")
                .label()
                .unwrap()
                .contains("Marqueur de conversation fictif")
        );
        std::fs::rename(&path, dir.0.join("retiré")).unwrap();
        window.click("reload", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("history-1").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
async fn history_locates_the_action_before_a_compaction_in_a_loaded_session(
    cx: &mut TestAppContext,
) {
    use std::{fmt::Write, time::Instant};
    let dir = crate::imports::Fixtures::new();
    let path = dir.0.join("events.jsonl");
    let mut log =
        String::from("{\"type\":\"session.start\",\"data\":{\"sessionId\":\"longue\"}}\n");
    for i in 0..50_000 {
        writeln!(log,r#"{{"type":"assistant.usage","timestamp":"2026-12-10T{:02}:{:02}:{:02}Z","data":{{"inputTokens":15}}}}"#,i/3600,i/60%60,i%60).unwrap();
    }
    log.push_str(r#"{"type":"user.message","timestamp":"2026-12-10T14:00:00Z","data":{"content":"Vérifie le prix"}}
{"type":"tool.execution_start","timestamp":"2026-12-10T14:01:00Z","data":{"toolCallId":"a","toolName":"view","arguments":{"path":"prix.rs"}}}
{"type":"session.compaction_complete","timestamp":"2026-12-10T14:02:00Z","data":{"success":true}}"#);
    std::fs::write(&path, log).unwrap();
    let handle = open_context(cx, 0, path.to_str().unwrap()).await;
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let start = Instant::now();
        window.click("timeline-compaction", cx);
        assert!(
            window
                .find("timeline-summary")
                .label()
                .unwrap()
                .contains("Compactage")
        );
        let reached = start.elapsed();
        let previous = Instant::now();
        window.press("left", cx);
        let label = window.find("timeline-summary").label().unwrap().to_string();
        assert!(
            label.contains("Lire") && label.contains("prix.rs"),
            "{label}"
        );
        eprintln!(
            "Compactage {:?} · action précédente {:?}",
            reached,
            previous.elapsed()
        );
        assert!(start.elapsed().as_secs() < 30);
    })
    .unwrap();
}

#[gpui_kit::test]
async fn large_session_remains_interactive(cx: &mut TestAppContext) {
    use std::{fmt::Write, time::Instant};
    let dir = crate::imports::Fixtures::new();
    let path = dir.0.join("events.jsonl");
    let mut log = String::from("{\"type\":\"session.start\",\"data\":{\"sessionId\":\"grand\"}}\n");
    for turn in 0..10_000 {
        for (second, kind, id) in [
            (0, "assistant.turn_start", "a"),
            (1, "tool.execution_start", "a"),
            (2, "tool.execution_start", "b"),
            (3, "tool.execution_complete", "a"),
            (4, "tool.execution_complete", "b"),
            (5, "assistant.turn_end", "a"),
        ] {
            writeln!(log, r#"{{"type":"{kind}","timestamp":"2026-12-10T{:02}:{:02}:{:02}Z","data":{{"turnId":"t{turn}","toolCallId":"{turn}{id}","toolName":"test","success":true}}}}"#, turn/480, (turn/8)%60, (turn%8)*7+second).unwrap();
        }
    }
    std::fs::write(&path, log).unwrap();
    let sources =
        Sources::parse(["--copilot".into(), path.to_string_lossy().into_owned()].into_iter())
            .unwrap();
    let (handle, view) = open_fixture(cx, 820., 480., Appearance::default(), 0).await;
    let library = sources.load(Harness::Copilot);
    let start = Instant::now();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, _| view.copilot.replace_library(library));
        window.render_frame(cx);
        click_label(window, "Copilot CLI", cx);
        window.render_frame(cx);
        eprintln!("Première trame {:?}", start.elapsed());
        window.click("timeline-plus", cx);
        window.click("timeline-all", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        eprintln!("Session chargée {:?}", start.elapsed());
        assert!(window.find("timeline").visible());
        assert!(
            window
                .find("timeline-duration")
                .label()
                .unwrap()
                .contains("×1")
        );
        let zoom = Instant::now();
        window.click("timeline-plus", cx);
        eprintln!("Zoom {:?}", zoom.elapsed());
        let pan = Instant::now();
        window.click("timeline-forward", cx);
        eprintln!("Déplacement {:?}", pan.elapsed());
        assert!(
            (1..15).contains(
                &window
                    .within("timeline")
                    .find_all_by_role(Role::ListBoxOption)
                    .len()
            )
        );
        assert!(
            window
                .find("timeline-duration")
                .label()
                .unwrap()
                .contains("×2")
        );
        window.click("timeline-all", cx);
        assert!(
            window
                .find("timeline-duration")
                .label()
                .unwrap()
                .contains("13 h 53 min 20 s")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
async fn timeline_discards_a_late_result_after_the_journal_changes(cx: &mut TestAppContext) {
    let dir = crate::imports::Fixtures::new();
    let path = dir.0.join("events.jsonl");
    let log = include_str!("../../../tests/fixtures/timeline/events.jsonl");
    std::fs::write(&path, log).unwrap();
    let mut sources =
        Sources::parse(["--copilot".into(), path.display().to_string()].into_iter()).unwrap();
    sources.test_cache = Some(dir.0.join("cache"));
    let (handle, view) = open_fixture(cx, 820., 480., Appearance::default(), 0).await;
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, _| {
            view.copilot
                .replace_library(sources.clone().load(Harness::Copilot));
            view.sources = sources;
        });
        window.render_frame(cx);
        click_label(window, "Copilot CLI", cx);
        window.click("timeline-plus", cx);
        std::fs::write(&path, log.replace("15:00:45", "15:01:45")).unwrap();
        window.click("reload", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let summary = window.find("timeline-duration").label().unwrap().to_owned();
        assert!(
            summary.contains("4 min 45 s") && summary.contains("×1"),
            "{summary}"
        );
        window.click("timeline-plus", cx);
        window.click("reload", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window
                .find("timeline-duration")
                .label()
                .unwrap()
                .contains("×2")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
async fn timeline_preserves_missing_times_and_partial_harness_coverage(cx: &mut TestAppContext) {
    let (handle, view) = open_fixture(cx, 820., 480., Appearance::default(), 0).await;
    for (harness, flag, path, active) in [
        (
            Harness::Codex,
            "--codex",
            "tests/fixtures/codex/exec.jsonl",
            "inconnu",
        ),
        (
            Harness::Claude,
            "--claude",
            "tests/fixtures/claude",
            "3 s (partiel)",
        ),
        (
            Harness::Antigravity,
            "--antigravity",
            "tests/fixtures/antigravity-cli",
            "2 s (partiel)",
        ),
    ] {
        let sources = Sources::parse([flag, path].map(String::from).into_iter()).unwrap();
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, _| {
                view.browser(harness).replace_library(sources.load(harness))
            });
            window.render_frame(cx);
            click_label(window, "Accueil", cx);
            click_label(window, harness.label(), cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let status = window.find("timeline-duration").label().unwrap().to_owned();
            assert!(status.contains(active), "{harness:?} {status}");
            window.click("timeline-next", cx);
            window.press("end", cx);
            let summary = window.find("timeline-summary").label().unwrap().to_owned();
            if harness == Harness::Codex {
                assert!(
                    summary.contains("Sans date") && !summary.contains("n° 3"),
                    "{summary}"
                );
                assert_eq!(window.find("timeline-start").disabled(), Some(true));
            } else {
                assert!(summary.contains("10 déc. 2026"), "{summary}");
            }
            window.press("t", cx);
            assert_eq!(
                window.find("timeline-summary").label(),
                Some(summary.as_str())
            );
        })
        .unwrap();
    }
}

#[gpui_kit::test]
async fn timeline_mouse_and_keyboard_restore_the_same_session(cx: &mut TestAppContext) {
    use gpui_kit::{InputEvent, Modifiers, ScrollDelta, ScrollEvent, point};
    for (interface, pointer) in [(0, false), (1, true), (0, true), (1, false)] {
        let appearance = Appearance {
            interface,
            code: interface,
        };
        let (handle, view) = open_fixture(cx, 820., 480., appearance, 0).await;
        let sources = Sources::parse(
            ["--copilot", "tests/fixtures/timeline/events.jsonl"]
                .map(String::from)
                .into_iter(),
        )
        .unwrap();
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, _| {
                view.time_zone = jiff::tz::TimeZone::UTC;
                view.copilot.replace_library(sources.load(Harness::Copilot))
            });
            window.render_frame(cx);
            click_label(window, "Accueil", cx);
            window.click("timeline-copilot", cx);
            assert_eq!(window.find("timeline").focused(), Some(true));
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let plot = window.find("timeline-plot").bounds();
            let compact = point(
                plot.left() + plot.size.width / 3.,
                plot.top() + plot.size.height * (2.5 / 6.),
            );
            window.pointer_move(compact, None, cx);
            let hover = window.find("timeline-summary").label().unwrap().to_owned();
            assert!(
                hover.contains("14:13 · Compactage") && !hover.contains("+00:00"),
                "{hover}"
            );
            if pointer {
                window.click("timeline-all", cx);
            } else {
                window.press("home", cx);
            }
            assert_eq!(window.find("timeline").focused(), Some(true));
            let step = |window: &mut Window, cx: &mut App| {
                if pointer {
                    window.click("timeline-next", cx);
                } else {
                    window.press("right", cx);
                }
            };
            for _ in 0..9 {
                step(window, cx);
            }
            if pointer {
                window.click("timeline-start", cx);
            } else {
                window.press("space", cx);
            }
            step(window, cx);
            assert_eq!(
                window.find("timeline-summary").label(),
                Some(hover.as_str())
            );
            step(window, cx);
            let label = window.find("timeline-period").label().unwrap().to_owned();
            assert!(
                label.contains("14:13:00, 14:13:30 +00:00[") && label.contains("1 compact."),
                "{label}"
            );
            if pointer {
                window.click("timeline-compare", cx);
                window.click("timeline-scale", cx);
                assert!(
                    window
                        .find("timeline-summary")
                        .label()
                        .unwrap()
                        .contains("14:13 ·")
                );
                window.click("timeline-scale", cx);
                window.double_click("timeline-plot", cx);
                assert!(
                    window
                        .find("timeline-duration")
                        .label()
                        .unwrap()
                        .contains("×2")
                );
                window.dispatch_event(
                    ScrollEvent {
                        position: plot.center(),
                        delta: ScrollDelta::Lines(point(0., 1.)),
                        modifiers: Modifiers {
                            control: true,
                            ..Default::default()
                        },
                        ..Default::default()
                    }
                    .to_platform_input(),
                    cx,
                );
                window.render_frame(cx);
                assert!(
                    window
                        .find("timeline-duration")
                        .label()
                        .unwrap()
                        .contains("×4")
                );
                window.drag(
                    plot.center(),
                    point(plot.left() + px(10.), plot.center().y),
                    cx,
                );
                window.click("timeline-all", cx);
                window.click("timeline-plus", cx);
                window.click("timeline-forward", cx);
                window.click("timeline-forward", cx);
                let edit = point(
                    plot.left() + plot.size.width / 3.,
                    plot.top() + plot.size.height * (4.5 / 6.),
                );
                window.pointer_down(edit, MouseButton::Left, cx);
                window.pointer_up(edit, MouseButton::Left, cx);
            } else {
                window.press("c", cx);
                window.press("t", cx);
                window.press("t", cx);
                for _ in 0..5 {
                    step(window, cx);
                }
                let summary = window.find("timeline-summary").label().unwrap().to_owned();
                assert!(summary.contains("Édition"), "{summary}");
                window.press("=", cx);
                window.press("enter", cx);
            }
            assert!(
                window
                    .try_find("timeline-back")
                    .is_some_and(|b| b.visible()),
                "pointer={pointer}"
            );
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.find_by_label("Lignes du diff").visible());
            if pointer {
                window.click("timeline-back", cx);
            } else {
                window.press("escape", cx);
            }
            assert!(
                window
                    .find("timeline-duration")
                    .label()
                    .unwrap()
                    .contains("×2")
            );
            assert!(
                window
                    .find("timeline-summary")
                    .label()
                    .unwrap()
                    .contains("Édition")
            );
            if pointer {
                window.click("timeline-start", cx);
                window.click("timeline-next", cx);
            } else {
                window.press("space", cx);
                window.press("right", cx);
            }
            assert!(
                window
                    .find("timeline-a")
                    .label()
                    .unwrap()
                    .contains("1 compact.")
            );
            assert!(
                window
                    .find("timeline-period")
                    .label()
                    .unwrap()
                    .contains("1 éd.")
            );
            window.click("timeline-expand", cx);
            assert!(window.find("timeline-period").visible());
            assert!(window.find("timeline-clear").bounds().right() <= px(820.));
            let height = window.find("timeline-events").bounds().size.height;
            assert!(height >= px(24.), "{height:?}");
            window.press("escape", cx);
            assert!(window.try_find("timeline-a").is_none());
        })
        .unwrap();
    }
}

#[gpui_kit::test]
async fn agent_export_cannot_link_a_missing_parent_to_the_session(cx: &mut TestAppContext) {
    let dir = crate::imports::Fixtures::new();
    let file = dir.0.join("spans.jsonl");
    std::fs::write(&file, r#"{"traceId":"t","spanId":"root","name":"invoke_agent","attributes":{"gen_ai.conversation.id":"parent"}}
{"traceId":"t","spanId":"x","parentSpanId":"missing","name":"invoke_agent","startTime":[1796803200,0],"endTime":[1796803260,0],"attributes":{"gen_ai.usage.input_tokens":30,"gen_ai.usage.output_tokens":0}}
{"traceId":"t","spanId":"chat","parentSpanId":"x","name":"chat","attributes":{"gen_ai.usage.input_tokens":20,"gen_ai.usage.output_tokens":0}}
{"traceId":"t","spanId":"y","parentSpanId":"x","name":"invoke_agent","startTime":[1796803210,0],"endTime":[1796803230,0],"attributes":{"gen_ai.usage.input_tokens":10,"gen_ai.usage.output_tokens":0}}
"#).unwrap();
    let sources =
        Sources::parse(["--otel".into(), file.display().to_string()].into_iter()).unwrap();
    let (handle, view) = open_fixture(cx, 820., 480., Appearance::default(), 0).await;
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |v, _| {
            v.copilot.replace_library(sources.load(Harness::Copilot))
        });
        window.render_frame(cx);
        click_label(window, "Copilot CLI", cx);
        assert!(
            window
                .find("orphan-scope")
                .label()
                .unwrap()
                .contains("missing")
        );
        assert_eq!(
            window
                .within("session-list")
                .find_all_by_role(Role::ListBoxOption)
                .len(),
            2
        );
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window
                .find("timeline-duration")
                .label()
                .unwrap()
                .contains("1 min 00 s")
        );
        click_label(window, "Sous-agents (1)", cx);
        assert!(
            window
                .find("agent-track-t-y")
                .label()
                .unwrap()
                .contains("20 s")
        );
        window.click("agents-total", cx);
        assert!(
            window
                .find("agents-measures")
                .label()
                .unwrap()
                .contains("30 tokens")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
async fn agent_usage_excludes_a_shutdown_total_even_before_the_last_child_event(
    cx: &mut TestAppContext,
) {
    let dir = crate::imports::Fixtures::new();
    let path = dir.0.join("events.jsonl");
    std::fs::write(&path, r#"{"type":"session.start","data":{"sessionId":"parent"}}
{"type":"assistant.usage","data":{"inputTokens":90,"outputTokens":10}}
{"type":"session.shutdown","data":{"modelMetrics":{"m":{"usage":{"inputTokens":110,"outputTokens":10}}}}}
{"type":"assistant.usage","agentId":"calcul","data":{"inputTokens":20,"outputTokens":0}}
"#).unwrap();
    let handle = open_context(cx, 1, path.to_str().unwrap()).await;
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        click_label(window, "Sous-agents (1)", cx);
        assert!(
            window
                .find("agents-measures")
                .label()
                .unwrap()
                .contains("100 tokens")
        );
        window.click("agents-total", cx);
        assert!(
            window
                .find("agents-measures")
                .label()
                .unwrap()
                .contains("120 tokens")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
async fn agent_invocation_totals_do_not_duplicate_child_usage(cx: &mut TestAppContext) {
    let dir = crate::imports::Fixtures::new();
    let file = dir.0.join("spans.jsonl");
    std::fs::write(&file, r#"{"traceId":"t","spanId":"root","name":"invoke_agent","attributes":{"gen_ai.conversation.id":"parent","gen_ai.usage.input_tokens":150,"gen_ai.usage.output_tokens":0}}
{"traceId":"t","spanId":"a","parentSpanId":"root","name":"invoke_agent","attributes":{"gen_ai.usage.input_tokens":50,"gen_ai.usage.output_tokens":0}}
{"traceId":"t","spanId":"chat","parentSpanId":"a","name":"chat","attributes":{"gen_ai.usage.input_tokens":20,"gen_ai.usage.output_tokens":0}}
{"traceId":"t","spanId":"b","parentSpanId":"a","name":"invoke_agent","attributes":{"gen_ai.usage.input_tokens":30,"gen_ai.usage.output_tokens":0}}
{"traceId":"t","spanId":"tool","parentSpanId":"b","name":"execute_tool","attributes":{"gen_ai.tool.call.id":"appel"}}
{"traceId":"t","spanId":"tool","parentSpanId":"b","name":"execute_tool","attributes":{"gen_ai.tool.call.id":"appel"}}
"#).unwrap();
    let sources =
        Sources::parse(["--otel".into(), file.display().to_string()].into_iter()).unwrap();
    let (handle, view) = open_fixture(cx, 820., 480., Appearance::default(), 0).await;
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |v, _| {
            v.copilot.replace_library(sources.load(Harness::Copilot))
        });
        window.render_frame(cx);
        click_label(window, "Copilot CLI", cx);
        click_label(window, "Sous-agents (2)", cx);
        window.press("tab", cx);
        window.press("c", cx);
        assert!(
            window
                .find("agents-measures")
                .label()
                .unwrap()
                .contains("indéterminé")
        );
        assert!(
            window
                .find("agent-track-t-a")
                .label()
                .unwrap()
                .contains("1 enfant")
        );
        window.press("down", cx);
        let total = window.find("agents-measures").label().unwrap().to_string();
        assert!(
            total.contains("50 tokens") && total.contains("1 appel"),
            "{total}"
        );
        window.press("c", cx);
        assert!(
            window
                .find("agents-measures")
                .label()
                .unwrap()
                .contains("20 tokens")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
async fn agent_with_no_unique_parent_stays_independent(cx: &mut TestAppContext) {
    let dir = crate::imports::Fixtures::new();
    for (i, (id, parent)) in [
        ("a", ""),
        ("b", ""),
        ("double", "a"),
        ("double", "b"),
        ("petit", "double"),
        ("seul", "absent"),
        ("enfant", "seul"),
    ]
    .into_iter()
    .enumerate()
    {
        let link = if parent.is_empty() {
            String::new()
        } else {
            format!(r#","thread_source":"subagent","parent_thread_id":"{parent}""#)
        };
        std::fs::write(
            dir.0.join(format!("rollout-{i}.jsonl")),
            format!(r#"{{"type":"session_meta","payload":{{"id":"{id}"{link}}}}}"#),
        )
        .unwrap();
    }
    let sources =
        Sources::parse(["--codex".into(), dir.0.display().to_string()].into_iter()).unwrap();
    let (handle, view) = open_fixture(cx, 820., 480., Appearance::default(), 0).await;
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |v, _| {
            v.codex.replace_library(sources.load(Harness::Codex))
        });
        window.render_frame(cx);
        click_label(window, "Codex", cx);
        let rows = window
            .within("session-list")
            .find_all_by_role(Role::ListBoxOption);
        assert_eq!(
            view.read(cx).codex.library.as_ref().unwrap().sessions.len(),
            6
        );
        let center = rows[0].bounds().center();
        window.pointer_down(center, MouseButton::Left, cx);
        window.pointer_up(center, MouseButton::Left, cx);
        window.press("end", cx);
        let orphan = window.find("orphan-scope").label().unwrap().to_string();
        assert!(
            orphan.contains("Orphelin") && orphan.contains("absent") && orphan.contains("1 enfant"),
            "{orphan}"
        );
        click_label(window, "Sous-agents (1)", cx);
        assert!(window.find("agent-track-enfant").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
async fn agent_totals_cover_only_the_selected_branch(cx: &mut TestAppContext) {
    let dir = crate::imports::Fixtures::new();
    let mut args = Vec::new();
    for (id, parent, tokens) in [
        ("parent", "", 100),
        ("calcul", "parent", 20),
        ("tests", "calcul", 30),
        ("calcul", "parent", 20),
        ("exclu", "parent", 999),
    ] {
        let link = if parent.is_empty() {
            r#""source":"cli""#.to_owned()
        } else {
            format!(
                r#""thread_source":"subagent","parent_thread_id":"{parent}","agent_nickname":"{id}""#
            )
        };
        let file = dir.0.join(format!("rollout-{}.jsonl", args.len()));
        std::fs::write(
            &file,
            format!(
                r#"{{"type":"session_meta","payload":{{"id":"{id}",{link}}}}}
{{"type":"turn.completed","usage":{{"input_tokens":{tokens},"output_tokens":0}}}}
"#
            ),
        )
        .unwrap();
        if id != "exclu" {
            args.extend(["--codex".to_owned(), file.display().to_string()]);
        }
    }
    let sources = Sources::parse(args.into_iter()).unwrap();
    let (handle, view) = open_fixture(cx, 820., 480., Appearance::default(), 0).await;
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |v, _| {
            v.codex.replace_library(sources.load(Harness::Codex))
        });
        window.render_frame(cx);
        click_label(window, "Codex", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let nested = (0..2)
            .map(|i| window.find(format!("branch-{i}")))
            .find(|row| row.label().unwrap().contains("tests"))
            .unwrap();
        assert!(
            nested.label().unwrap().contains("Parent · calcul"),
            "{:?}",
            nested.label()
        );
        assert_eq!(nested.expanded(), Some(false));
        click_label(window, "Sous-agents (2)", cx);
        assert!(window.try_find("agent-track-exclu").is_none());
        assert!(
            window
                .find("agent-track-calcul")
                .label()
                .unwrap()
                .contains("1 enfant")
        );
        assert!(
            window
                .find("agents-measures")
                .label()
                .unwrap()
                .contains("100 tokens")
        );
        window.press("tab", cx);
        assert_eq!(window.find("agent-list").focused(), Some(true));
        window.press("left", cx);
        assert!(window.try_find("agent-track-tests").is_none());
        window.press("right", cx);
        assert!(window.find("agent-track-tests").visible());
        window.press("c", cx);
        let total = window.find("agents-measures").label().unwrap().to_owned();
        assert!(
            total.contains("150 tokens") && !total.contains("partiel"),
            "{total}"
        );
        let scope = window.find("agents-scope").label().unwrap().to_owned();
        assert!(
            scope.contains("calcul") && scope.contains("tests"),
            "{scope}"
        );
        let rows = window
            .within("agent-list")
            .find_all_by_role(Role::ListBoxOption);
        assert_eq!(rows.len(), 3);
        for (row, own) in rows.iter().zip(["100 tokens", "20 tokens", "30 tokens"]) {
            assert!(row.label().unwrap().contains(own), "{:?}", row.label());
        }
        window.press("down", cx);
        assert!(
            window
                .find("agents-measures")
                .label()
                .unwrap()
                .contains("50 tokens")
        );
        window.press("c", cx);
        assert!(
            window
                .find("agents-measures")
                .label()
                .unwrap()
                .contains("20 tokens")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
async fn parallel_track_opens_the_child_diff_and_restores_the_parent(cx: &mut TestAppContext) {
    for (interface, mouse) in [(0, true), (1, false), (0, false), (1, true)] {
        let handle = open_context(cx, interface, "tests/fixtures/parallel/events.jsonl").await;
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            for _ in 0..8 {
                if mouse {
                    window.click("timeline-next", cx);
                } else {
                    window.press("right", cx);
                }
            }
            assert!(
                window
                    .find("timeline-summary")
                    .label()
                    .unwrap()
                    .contains("10:03 ·")
            );
            window.click("timeline-plus", cx);
            click_label(window, "Sous-agents (3)", cx);
            let rows = window
                .within("agent-list")
                .find_all_by_role(Role::ListBoxOption);
            assert_eq!(rows[1].selected(), Some(true));
            if mouse {
                window.click("agent-track-calcul", cx);
            } else {
                window.press("tab", cx);
                window.press("enter", cx);
            }
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let summary = window.find("timeline-summary").label().unwrap().to_string();
            assert!(
                summary.contains("10:03 ·") && summary.contains("edit"),
                "{summary}"
            );
            window.click("detail-mode", cx);
            assert_eq!(
                window.find("summary-consumed").label(),
                Some("Tokens consommés · 20 tokens")
            );
            window.click("detail-mode", cx);
            assert_eq!(
                window.find("timeline-summary").label(),
                Some(summary.as_str())
            );
            assert!(window.try_find("context-current").is_none());
            window.click("timeline-expand", cx);
            assert!(
                window
                    .find("context-current")
                    .label()
                    .unwrap()
                    .contains("850")
            );
            window.click("timeline-expand", cx);
            assert!(
                window
                    .find("thread-tokens")
                    .label()
                    .unwrap()
                    .contains("20 tokens")
            );
            activate(window, cx, mouse, "thread-total");
            assert!(
                window
                    .find("thread-tokens")
                    .label()
                    .unwrap()
                    .contains("Cumul")
            );
            if mouse {
                window.click("timeline-next", cx);
            } else {
                for _ in 0..32 {
                    if window.find("timeline").focused() == Some(true) {
                        break;
                    }
                    window.press("tab", cx);
                }
                window.press("right", cx);
            }
            let edit = window.find("timeline-summary").label().unwrap().to_string();
            assert!(edit.contains("prix.rs"), "{edit}, souris={mouse}");
            if mouse {
                window.click("timeline-open", cx);
            } else {
                window.press("enter", cx);
            }
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.find_by_label("Lignes du diff").visible());
            if mouse {
                window.click("timeline-back", cx);
            } else {
                window.press("escape", cx);
            }
            activate(window, cx, mouse, "agents-back");
            if mouse {
                window.click("agent-track-atelier", cx);
            } else {
                window.press("home", cx);
                window.press("enter", cx);
            }
            assert!(
                window
                    .find("timeline-duration")
                    .label()
                    .unwrap()
                    .contains("×2")
            );
            assert!(
                window
                    .find("timeline-summary")
                    .label()
                    .unwrap()
                    .contains("10:03 ·")
            );
        })
        .unwrap();
    }
}

#[gpui_kit::test]
async fn parallel_tracks_share_the_session_clock(cx: &mut TestAppContext) {
    let handle = open_context(cx, 0, "tests/fixtures/parallel/events.jsonl").await;
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("detail-mode", cx);
        assert_eq!(
            window.find("summary-consumed").label(),
            Some("Tokens consommés · 100 tokens")
        );
        assert_eq!(
            window.find("agent-consumed-calcul").label(),
            Some("Tokens consommés · 20 tokens")
        );
        assert_eq!(
            window.find("agent-active-calcul").label(),
            Some("Durée active · 600000 ms")
        );
        assert_eq!(
            window.find("agent-consumed-revue").label(),
            Some("Tokens consommés · Indisponible")
        );
        assert_eq!(
            window.find("all-threads-consumed").label(),
            Some("Tokens consommés · 150 tokens (partiel)")
        );
        window.click("detail-mode", cx);
        assert!(window.try_find("agent-consumed-calcul").is_none());
        click_label(window, "Sous-agents (3)", cx);
        let rows = window
            .within("agent-list")
            .find_all_by_role(Role::ListBoxOption);
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[0].selected(), Some(true));
        let list = window.find("agent-list").bounds();
        let last = rows[3].bounds();
        assert!(last.bottom() <= list.bottom(), "{last:?} dans {list:?}");
        let mut previous = None;
        let quads = window.painted_quads();
        let color = super::Palette::current(cx).muted;
        for id in ["calcul", "tests", "revue"] {
            let lane = window.find(format!("agent-track-{id}"));
            assert!(lane.visible());
            assert!(lane.label().unwrap().contains("10 min 00 s"));
            let bounds = lane.bounds();
            let center = bounds.center().scale(window.scale_factor());
            let bar = quads
                .iter()
                .find(|q| q.bounds.contains(&center) && q.background.as_solid() == Some(color))
                .expect("activité visible sur la piste");
            let edges = (bar.bounds.left(), bar.bounds.right());
            assert!(
                bar.bounds.size.width.0
                    > f32::from(bounds.size.width) * window.scale_factor() * 0.95
            );
            assert_eq!(edges, previous.unwrap_or(edges));
            previous = Some(edges);
        }
        let times = window.find("agents-duration").label().unwrap().to_owned();
        assert!(
            times.contains("Union 10 min 00 s") && times.contains("Cumul des fils 30 min 00 s"),
            "{times}"
        );
        window.click("agents-total", cx);
        let tokens = window.find("agents-measures").label().unwrap().to_owned();
        assert!(
            tokens.contains("150 tokens") && tokens.contains("partiel"),
            "{tokens}"
        );
    })
    .unwrap();
}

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
        assert_eq!(
            window.find("session-model").label(),
            Some("Modèle · claude-test")
        );
        click_label(window, "Sous-agents (1)", cx);
        let rows = window
            .within("agent-list")
            .find_all_by_role(Role::ListBoxOption);
        assert_eq!(rows.len(), 2);
        let label = rows[1].label().unwrap().to_owned();
        assert!(
            label.contains("claude-aux · test.rs · 10 tokens · 1 édition"),
            "{label}"
        );
        let name = window.find("agent-name-1").bounds();
        let model = window.find("agent-model-1").bounds();
        assert_eq!(model.left(), name.left());
        assert!(model.top() >= name.bottom());
        assert!(model.bottom() <= rows[1].bounds().bottom());
        click_label(window, &label, cx);
        assert_eq!(
            window.find("session-model").label(),
            Some("Modèle · claude-aux")
        );
        window.click("agents-back", cx);
        assert_eq!(
            window.find("session-model").label(),
            Some("Modèle · claude-test")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
async fn session_header_follows_the_selected_thread(cx: &mut TestAppContext) {
    let (handle, view) = open_fixture(cx, 820., 480., Appearance::default(), 1).await;
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, _| {
            let sessions = &mut view.codex.library.as_mut().unwrap().sessions;
            sessions[0].title = Some("W".repeat(1024));
            sessions[1].models.insert("autre-modèle".into());
        });
        window.render_frame(cx);
        window.hover("session-title", cx);
        window.render_frame(cx);
        let full = window.find("exact-session-title");
        assert_eq!(full.label().unwrap().len(), 1024);
        let bounds = full.bounds();
        assert!(
            bounds.left() >= px(0.)
                && bounds.right() <= px(820.)
                && bounds.top() >= px(0.)
                && bounds.bottom() <= px(480.)
                && bounds.size.height > px(100.),
            "{bounds:?}"
        );
        let last = window.find_by_label("Sous-agents (2)").bounds();
        let model = window.find("session-model").bounds();
        assert!(last.bottom() <= model.top());
        assert!(window.find("session-title").bounds().right() <= model.left());
        assert!(model.right() <= window.find("detail-mode").bounds().left());
        assert_eq!(
            window.find("session-model").label(),
            Some("Modèle · gpt-5.4")
        );
        let rows = window
            .within("session-list")
            .find_all_by_role(Role::ListBoxOption);
        let label = rows[1].label().unwrap().to_owned();
        click_label(window, &label, cx);
        assert_eq!(window.find_by_label("Synthèse").selected(), Some(true));
        assert!(
            window
                .find("session-title")
                .label()
                .unwrap()
                .starts_with("Session du ")
        );
        assert!(window.try_find("exact-session-title").is_none());
        let model = window.find("session-model");
        assert!(model.visible());
        assert_eq!(model.label(), Some("Modèles · autre-modèle, gpt-5.4-mini"));
        assert!(model.bounds().bottom() <= window.find("timeline-duration").bounds().top());
        let rows = window
            .within("session-list")
            .find_all_by_role(Role::ListBoxOption);
        let label = rows[2].label().unwrap().to_owned();
        click_label(window, &label, cx);
        assert_eq!(
            window.find("session-title").label(),
            Some("Session sans titre")
        );
        assert_eq!(
            window.find("session-model").label(),
            Some("Modèle non renseigné")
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
                for browser in view.all_browsers_mut() {
                    browser.library.get_or_insert_default().installed = installed
                        .contains(&browser.harness)
                        .then_some(crate::imports::Systems::WSL);
                }
                cx.notify();
            });
            window.render_frame(cx);
            click_label(window, "Accueil", cx);
            assert!(
                window.find_by_label("Démos").bounds().right()
                    <= window.find("appearance").bounds().left()
            );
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

fn load_claude_and_antigravity(view: &Entity<AgentReplay>, cx: &mut App) {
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
    view.update(cx, |view, _| {
        for harness in [Harness::Claude, Harness::Antigravity] {
            view.browser(harness)
                .replace_library(sources.clone().load(harness));
        }
        view.sources = sources;
    });
}

#[gpui_kit::test]
async fn compare_claude_and_antigravity_with_the_same_id(cx: &mut TestAppContext) {
    let (handle, view) = open_fixture(cx, 820., 480., Appearance::default(), 0).await;
    cx.update_window(handle, |_, window, cx| {
        load_claude_and_antigravity(&view, cx);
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

async fn project_fixture(
    cx: &mut TestAppContext,
    interface: usize,
    dir: &std::path::Path,
) -> AnyWindowHandle {
    for (name, body) in [
        (
            "prior",
            r#"{"type":"session_meta","payload":{"id":"prior","source":"cli","timestamp":"2026-12-09T08:00:00Z","cwd":"/a/atelier"}}"#,
        ),
        (
            "later",
            r#"{"type":"session_meta","payload":{"id":"later","source":"cli","timestamp":"2026-12-10T23:30:00Z","cwd":"/b/atelier"}}"#,
        ),
        (
            "unknown",
            r#"{"type":"session_meta","payload":{"id":"unknown","title":"/a/atelier","source":"cli","cwd":"/a/atelier"}}
{"type":"event_msg","payload":{"type":"user_message","message":"/a/atelier","cwd":"/c/leak"}}"#,
        ),
        (
            "copy",
            r#"{"type":"session_meta","payload":{"id":"unknown","source":"cli","cwd":"/b/atelier"}}"#,
        ),
    ] {
        std::fs::write(dir.join(format!("rollout-{name}.jsonl")), body).unwrap();
    }
    let copilot = dir.join("events.jsonl");
    std::fs::write(
        &copilot,
        include_str!("../../../tests/fixtures/parallel/events.jsonl")
            .replace(
                r#""sessionId":"atelier""#,
                r#""sessionId":"atelier","context":{"cwd":"/a/atelier"}"#,
            )
            .replacen("2026-12-10T10:00:00Z", "2026-12-09T20:00:00Z", 1),
    )
    .unwrap();
    let sources = Sources::parse(
        [
            "--codex".into(),
            dir.display().to_string(),
            "--copilot".into(),
            copilot.display().to_string(),
        ]
        .into_iter(),
    )
    .unwrap();
    let (handle, view) = open_fixture(
        cx,
        820.,
        480.,
        Appearance {
            interface,
            code: interface,
        },
        0,
    )
    .await;
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |v, _| {
            v.preferences = Some(dir.join("appearance.json"));
            v.time_zone = jiff::tz::TimeZone::get("Europe/Paris").unwrap();
            v.sources = sources.clone();
            v.sources.test_cache = Some(dir.join("cache"));
            for harness in Harness::ALL {
                v.browser(harness)
                    .replace_library(sources.clone().load(harness));
            }
        });
        window.render_frame(cx);
        click_label(window, "Projets", cx);
    })
    .unwrap();
    cx.run_until_parked();
    handle
}

fn project_rows(window: &mut Window) -> Vec<String> {
    window
        .within("project-sessions")
        .find_all_by_role(Role::ListBoxOption)
        .iter()
        .map(|row| row.label().unwrap().to_string())
        .collect()
}

#[gpui_kit::test]
async fn projects_keep_conflicting_roots_unassigned_and_order_by_local_activity(
    cx: &mut TestAppContext,
) {
    let dir = crate::imports::Fixtures::new();
    let handle = project_fixture(cx, 0, &dir.0).await;
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let rows = project_rows(window);
        for (ix, day, id) in [
            (0, "11 déc. 2026", "later"),
            (1, "10 déc. 2026", "atelier"),
            (2, "9 déc. 2026", "prior"),
        ] {
            assert!(rows[ix].contains(day) && rows[ix].contains(id), "{rows:?}");
        }
        assert!(
            rows[1].contains("Copilot CLI") && rows[1].contains("100 tokens"),
            "{rows:?}"
        );
        assert!(rows[0].contains("— tokens"));
        click_label(window, "/b/atelier", cx);
        let rows = project_rows(window);
        assert_eq!(rows.len(), 1);
        assert!(rows[0].contains("later") && rows[0].contains("cwd"));
        click_label(window, "Sans projet", cx);
        let rows = project_rows(window);
        assert_eq!(rows.len(), 1);
        assert!(
            rows[0].contains("unknown")
                && rows[0].contains("Date inconnue")
                && rows[0].contains("ambigu"),
            "{rows:?}"
        );
        assert!(window.try_find_by_label("/c/leak").is_none());
    })
    .unwrap();
}

fn filter_copilot_day(handle: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        click_label(window, "/a/atelier", cx);
        for input in ["projects-from", "projects-until"] {
            window.click(input, cx);
            window.input("2026-12-10", cx);
        }
        click_label(window, "Copilot", cx);
    })
    .unwrap();
    cx.run_until_parked();
}

#[gpui_kit::test]
async fn projects_combine_local_days_harness_and_root_including_overlaps(cx: &mut TestAppContext) {
    let dir = crate::imports::Fixtures::new();
    for interface in [0, 1] {
        let handle = project_fixture(cx, interface, &dir.0).await;
        filter_copilot_day(handle, cx);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let rows = project_rows(window);
            assert_eq!(rows.len(), 1);
            assert!(rows[0].contains("9 déc. 2026") && rows[0].contains("10 déc. 2026"));
            click_label(window, "Tous", cx);
            assert_eq!(project_rows(window).len(), 1);
            click_label(window, "Tous les projets", cx);
            assert_eq!(project_rows(window).len(), 1);
            click_label(window, "/b/atelier", cx);
            assert!(
                window
                    .find("projects-empty")
                    .label()
                    .unwrap()
                    .contains("Aucune session")
            );
            window.click("projects-clear", cx);
            assert_eq!(window.find("projects-count").label(), Some("Sessions (4)"));
        })
        .unwrap();
    }
}

#[gpui_kit::test]
async fn projects_restore_filters_after_opening_an_agent_and_its_rules(cx: &mut TestAppContext) {
    let dir = crate::imports::Fixtures::new();
    for (interface, mouse) in [(0, true), (1, false), (0, false), (1, true)] {
        let handle = project_fixture(cx, interface, &dir.0).await;
        filter_copilot_day(handle, cx);
        let initial = cx
            .update_window(handle, |_, window, cx| {
                window.render_frame(cx);
                let initial = project_rows(window);
                if mouse {
                    click_label(window, &initial[0], cx);
                } else {
                    activate(window, cx, false, "project-sessions");
                }
                initial
            })
            .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.find("timeline").visible());
            click_label(window, "Sous-agents (3)", cx);
            if mouse {
                window.click("agent-track-calcul", cx);
            } else {
                window.press("tab", cx);
                window.press("home", cx);
                window.press("down", cx);
                window.press("enter", cx);
            }
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(
                window
                    .find("thread-tokens")
                    .label()
                    .unwrap()
                    .contains("20 tokens")
            );
            click_label(window, "Modifications", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.find_by_label("Lignes du diff").visible());
            activate(window, cx, mouse, "review");
            assert!(window.find("review-load").visible());
            if mouse {
                window.click("agents-back", cx);
            } else {
                window.press("escape", cx);
            }
            assert!(window.find("agent-list").visible());
            if mouse {
                window.click("projects-back", cx);
            } else {
                window.press("escape", cx);
            }
            assert_eq!(window.find("project-sessions").focused(), Some(true));
            assert_eq!(project_rows(window), initial);
            assert_eq!(window.find_by_label("Copilot").selected(), Some(true));
            assert_eq!(window.find_by_label("/a/atelier").selected(), Some(true));
            window.click("projects-clear", cx);
            assert_eq!(window.find("projects-count").label(), Some("Sessions (4)"));
        })
        .unwrap();
    }
}

#[gpui_kit::test]
async fn projects_correct_one_ambiguous_session_locally_and_reopen_it(cx: &mut TestAppContext) {
    let dir = crate::imports::Fixtures::new();
    for (interface, mouse) in [(0, true), (1, false)] {
        let handle = project_fixture(cx, interface, &dir.0).await;
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            click_label(window, "Sans projet", cx);
            let session = project_rows(window).remove(0);
            click_label(window, &session, cx);
            activate(window, cx, mouse, "project-assign");
            if mouse {
                click_label(window, "/b/atelier", cx);
            } else {
                window.press("end", cx);
                window.press("enter", cx);
            }
        })
        .unwrap();
        cx.run_until_parked();
        let reopened = project_fixture(cx, interface, &dir.0).await;
        cx.update_window(reopened, |_, window, cx| {
            window.render_frame(cx);
            click_label(window, "/b/atelier", cx);
            let rows = project_rows(window);
            assert_eq!(rows.len(), 2);
            assert!(rows[0].contains("later") && rows[0].contains("cwd"));
            assert!(
                rows[1].contains("unknown") && rows[1].contains("manuel"),
                "{rows:?}"
            );
            click_label(window, &rows[1], cx);
            activate(window, cx, mouse, "project-assign");
            if mouse {
                click_label(window, "Automatique", cx);
            } else {
                window.press("home", cx);
                window.press("enter", cx);
            }
            window.click("projects-back", cx);
            assert_eq!(project_rows(window).len(), 1);
            click_label(window, "Sans projet", cx);
            assert!(project_rows(window)[0].contains("unknown"));
        })
        .unwrap();
        cx.run_until_parked();
    }
}

#[gpui_kit::test]
async fn projects_restore_the_scrolled_row_by_keyboard(cx: &mut TestAppContext) {
    let (handle, _) = open_fixture(cx, 820., 480., Appearance::default(), 1000).await;
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        click_label(window, "Projets", cx);
        click_label(window, "Sans projet", cx);
        for _ in 0..24 {
            if window.find("project-sessions").focused() == Some(true) {
                break;
            }
            window.press("tab", cx);
        }
        let first = project_rows(window).remove(0);
        window.press("pagedown", cx);
        assert!(
            window
                .try_find_by_label(&first)
                .is_none_or(|row| row.selected() == Some(false))
        );
        window.press("end", cx);
        let rows = project_rows(window);
        let last = rows.last().unwrap();
        assert!(last.contains("fixture-999"));
        let top = window.find_by_label(last).bounds().top();
        window.press("enter", cx);
        window.press("escape", cx);
        let restored = window.find_by_label(last);
        assert_eq!(restored.selected(), Some(true));
        assert_eq!(restored.bounds().top(), top);
    })
    .unwrap();
}

#[gpui_kit::test]
async fn projects_report_unknown_dates_without_counting_them_as_matches(cx: &mut TestAppContext) {
    let dir = crate::imports::Fixtures::new();
    let handle = project_fixture(cx, 1, &dir.0).await;
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("projects-from", cx);
        window.input("2026-12-10", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("projects-count").label(), Some("Sessions (2)"));
        assert_eq!(
            window.find("projects-undated").label(),
            Some("Sans date · 1 hors filtre")
        );
        window.click("projects-until", cx);
        window.input("2026-12-09", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("projects-error").label(),
            Some("La fin précède le début.")
        );
        window.click("projects-clear", cx);
        assert_eq!(window.find("projects-count").label(), Some("Sessions (4)"));
    })
    .unwrap();
}

#[gpui_kit::test]
async fn projects_follow_the_opened_session_when_activity_reorders_the_list(
    cx: &mut TestAppContext,
) {
    let dir = crate::imports::Fixtures::new();
    let handle = project_fixture(cx, 0, &dir.0).await;
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let first = project_rows(window).remove(0);
        assert!(first.contains("later"));
        click_label(window, &first, cx);
        std::fs::write(dir.0.join("rollout-incoming.jsonl"),
            r#"{"type":"session_meta","payload":{"id":"incoming","source":"cli","timestamp":"2026-12-12T10:00:00Z","cwd":"/a/atelier"}}"#).unwrap();
        window.press("ctrl-r",cx);
    }).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("projects-back", cx);
        let rows = window
            .within("project-sessions")
            .find_all_by_role(Role::ListBoxOption);
        assert!(rows[0].label().unwrap().contains("incoming"));
        assert!(rows[1].label().unwrap().contains("later"));
        assert_eq!(rows[1].selected(), Some(true));
    })
    .unwrap();
}

#[gpui_kit::test]
async fn projects_filter_the_observed_interval_even_without_a_start_timestamp(
    cx: &mut TestAppContext,
) {
    let dir = crate::imports::Fixtures::new();
    std::fs::write(
        dir.0.join("rollout-observed.jsonl"),
        r#"{"type":"session_meta","payload":{"id":"observed","source":"cli","cwd":"/b/atelier"}}
{"type":"event_msg","timestamp":"2026-12-09T08:00:00Z","payload":{"type":"task_started"}}
{"type":"event_msg","timestamp":"2026-12-11T08:00:00Z","payload":{"type":"task_complete"}}"#,
    )
    .unwrap();
    let handle = project_fixture(cx, 1, &dir.0).await;
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        click_label(window, "/b/atelier", cx);
        window.click("projects-until", cx);
        window.input("2026-12-10", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("projects-count").label(), Some("Sessions (1)"));
        let row = project_rows(window).remove(0);
        assert!(
            row.contains("observed") && row.contains("9 déc. 2026") && row.contains("11 déc. 2026"),
            "{row}"
        );
    })
    .unwrap();
}

#[gpui_kit::test]
async fn projects_group_windows_worktrees_and_follow_the_main_root_on_reload(
    cx: &mut TestAppContext,
) {
    let dir = crate::imports::Fixtures::new();
    let write = |id: &str, cwd: &str| {
        let record = serde_json::json!({"type":"session_meta","payload":{"id":id,"cwd":cwd}});
        std::fs::write(
            dir.0.join(format!("rollout-{id}.jsonl")),
            record.to_string(),
        )
        .unwrap();
    };
    let first = r"C:\Users\demo\.codex\worktrees\04d4\agent-replay";
    let second = r"C:\Users\demo\.codex\worktrees\1eb5\agent-replay";
    let main = r"C:\Users\demo\projets\agent-replay";
    write("alpha", first);
    write("beta", second);
    let handle = project_fixture(cx, 0, &dir.0).await;
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        click_label(window, "Sans projet", cx);
        window.press("end", cx);
        window.press("enter", cx);
        let label = format!("agent-replay, 2 worktrees, {first}");
        assert_eq!(window.find_by_label(&label).selected(), Some(true));
        let rows = project_rows(window);
        assert_eq!(rows.len(), 2);
        for (id, path) in [("04d4", first), ("1eb5", second)] {
            assert!(
                rows.iter()
                    .any(|row| row.contains(&format!("Worktree {id} · cwd · {path}")))
            );
        }
        write("principal", main);
        window.press("ctrl-r", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let label = format!("agent-replay, 2 worktrees, {main}");
        assert_eq!(window.find_by_label(&label).selected(), Some(true));
        assert_eq!(window.find("project-path").label(), Some(main));
        assert_eq!(window.find("projects-count").label(), Some("Sessions (3)"));
    })
    .unwrap();
}

#[gpui_kit::test]
async fn projects_expose_the_full_root_when_paths_share_a_long_prefix(cx: &mut TestAppContext) {
    let dir = crate::imports::Fixtures::new();
    let prefix = "/home/fixture/Documents/travail/clients/";
    for id in ["nord", "sud"] {
        let cwd = format!("{prefix}{id}/atelier");
        let record = serde_json::json!({"type":"session_meta","payload":{"id":id,"cwd":cwd}});
        std::fs::write(
            dir.0.join(format!("rollout-{id}.jsonl")),
            record.to_string(),
        )
        .unwrap();
    }
    let handle = project_fixture(cx, 1, &dir.0).await;
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        click_label(window, "Sans projet", cx);
        window.press("end", cx);
        assert_eq!(
            window.find("project-path").label(),
            Some(format!("{prefix}sud/atelier").as_str())
        );
        window.press("up", cx);
        assert_eq!(
            window.find("project-path").label(),
            Some(format!("{prefix}nord/atelier").as_str())
        );
        window.press("enter", cx);
        let rows = project_rows(window);
        assert_eq!(rows.len(), 1);
        assert!(rows[0].contains("nord"));
    })
    .unwrap();
}

#[gpui_kit::test]
async fn session_names_follow_the_open_thread_and_comparison(cx: &mut TestAppContext) {
    let title = "Rapprocher les paiements des commandes et vérifier les remboursements partiels du mois de décembre";
    let other = "Paniers en attente";
    let dir = crate::imports::Fixtures::new();
    let codex = dir.0.join(".codex");
    std::fs::create_dir_all(codex.join("sessions")).unwrap();
    let copilot = dir.0.join("copilot");
    std::fs::create_dir(&copilot).unwrap();
    std::fs::write(
        codex.join("sessions/rollout-fictif.jsonl"),
        r#"{"type":"session_meta","payload":{"id":"a","title":"Ancien titre"}}"#,
    )
    .unwrap();
    std::fs::write(
        codex.join("session_index.jsonl"),
        format!(r#"{{"id":"a","thread_name":"{title}"}}"#),
    )
    .unwrap();
    std::fs::write(
        copilot.join("events.jsonl"),
        r#"{"type":"session.start","data":{"sessionId":"a"}}
{"type":"session.title_changed","data":{}}"#,
    )
    .unwrap();
    std::fs::write(
        copilot.join("workspace.yaml"),
        format!("id: a\nsummary: {other}\n"),
    )
    .unwrap();
    let claude = dir.0.join("a.jsonl");
    std::fs::write(
        &claude,
        r#"{"type":"user","sessionId":"a"}
{"type":"ai-title","sessionId":"a","aiTitle":"Vérifier les livraisons"}"#,
    )
    .unwrap();
    let sources = Sources::parse(
        [
            "--codex",
            codex.to_str().unwrap(),
            "--copilot",
            copilot.to_str().unwrap(),
            "--claude",
            claude.to_str().unwrap(),
        ]
        .map(str::to_owned)
        .into_iter(),
    )
    .unwrap();
    for (interface, width, height) in [(0, 820., 480.), (1, 1080., 620.)] {
        let (handle, view) =
            open_fixture(cx, width, height, Appearance { interface, code: 0 }, 0).await;
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |v, _| {
                v.sources = sources.clone();
                for harness in [Harness::Codex, Harness::Copilot] {
                    v.browser(harness)
                        .replace_library(sources.clone().load(harness));
                }
            });
            window.render_frame(cx);
            click_label(window, "Accueil", cx);
            assert!(window.find("recent-codex").label().unwrap().contains(title));
            let recent = window.within("recent-codex").find("recent-title").bounds();
            assert!(
                recent.size.height > px(24.) && recent.size.height <= px(44.),
                "{recent:?}"
            );
            window.click("recent-codex", cx);
            let row = window.within("session-list").find("row-title").bounds();
            assert!(
                row.size.height > px(20.) && row.size.height <= px(40.),
                "{row:?}"
            );
            let rows = window
                .within("session-list")
                .find_all_by_role(Role::ListBoxOption);
            assert!(rows[0].label().unwrap().starts_with(title));
            let header = window.find("session-title");
            assert_eq!(header.label(), Some(title));
            assert!(header.visible() && header.bounds().size.width > rows[0].bounds().size.width);
            assert!(header.bounds().top() >= window.find_by_label("Synthèse").bounds().bottom());
            if interface == 0 {
                window.press("tab", cx);
                window.press("tab", cx);
                assert_eq!(window.find("session-title").focused(), Some(true));
            } else {
                window.hover("session-title", cx);
            }
            window.render_frame(cx);
            let full = window.find("exact-session-title");
            assert_eq!(full.label(), Some(title));
            assert!(full.visible() && full.bounds().right() <= px(width));
            assert!(full.bounds().size.height > window.find("session-title").bounds().size.height);
            window.press("tab", cx);
            window.click("session-search", cx);
            window.input("inexistant", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.find("search-empty").visible());
            assert_eq!(window.find("session-title").label(), Some(title));
            click_label(window, "Statistiques", cx);
            window.click("compare-open", cx);
            let rows = window
                .within("comparison-list")
                .find_all_by_role(Role::ListBoxOption);
            assert!(
                rows[0]
                    .label()
                    .unwrap()
                    .starts_with(&format!("Ajouter · {other}"))
            );
            window.press("space", cx);
            window.press("escape", cx);
            assert!(window.find_by_label(other).visible());
            click_label(window, "Copilot CLI", cx);
            assert_eq!(window.find("session-title").label(), Some(other));
            view.update(cx, |v, _| {
                v.browser(Harness::Claude)
                    .replace_library(sources.clone().load(Harness::Claude));
            });
            click_label(window, "Claude Code", cx);
            assert_eq!(
                window.find("session-title").label(),
                Some("Vérifier les livraisons")
            );
        })
        .unwrap();
    }
}

#[gpui_kit::test]
async fn search_exposes_early_matches_and_reports_its_limit(cx: &mut TestAppContext) {
    let (handle, view) = open_fixture(cx, 820., 480., Appearance::default(), 220).await;
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |v, _| {
            for entry in &mut v.codex.library.as_mut().unwrap().sessions[2..] {
                entry.title = Some("Archive".into());
            }
        });
        window.press("ctrl-k", cx);
        window.input("archive", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let status = window.find("global-status");
        let text = status.label().unwrap();
        assert!(
            text.contains("200 résultats") && text.contains("Limite"),
            "{text}"
        );
        let hits = window
            .within("global-results")
            .find_all_by_role(Role::ListBoxOption);
        assert!(hits[0].label().unwrap().contains("fixture-0"));
        window.press("escape", cx);
        window.press("ctrl-k", cx);
        window.input("inexistant", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("global-results").is_none());
        assert!(
            window
                .find("global-status")
                .label()
                .unwrap()
                .contains("Aucun résultat")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
async fn global_search_only_uses_imported_metadata_and_the_open_rule_book(cx: &mut TestAppContext) {
    let (handle, _) = open_fixture(cx, 1080., 620., Appearance::default(), 0).await;
    for (query, expected) in [
        ("prix.rs", "Fichier"),
        ("rust-review", "Skill"),
        ("projet", "Serveur MCP"),
        ("elegant", ""),
    ] {
        cx.update_window(handle, |_, window, cx| {
            window.press("ctrl-k", cx);
            window.input(query, cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            if expected.is_empty() {
                assert!(window.try_find("global-results").is_none());
            } else {
                let hits = window
                    .within("global-results")
                    .find_all_by_role(Role::ListBoxOption);
                let hit = hits
                    .iter()
                    .find(|hit| hit.label().unwrap().starts_with(expected))
                    .unwrap();
                if matches!(expected, "Skill" | "Serveur MCP") {
                    click_label(window, hit.label().unwrap(), cx);
                    window.render_frame(cx);
                    assert!(
                        window
                            .find("inventory-match")
                            .label()
                            .unwrap()
                            .contains(query)
                    );
                }
            }
            window.press("escape", cx);
        })
        .unwrap();
    }
    cx.update_window(handle, |_, window, cx| open_review(window, cx, None))
        .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.press("ctrl-k", cx);
        window.input("elegant", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let hits = window
            .within("global-results")
            .find_all_by_role(Role::ListBoxOption);
        assert_eq!(hits.len(), 1);
        assert!(hits[0].label().unwrap().starts_with("Règle"));
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("rule-source").label(), Some("AGENTS.md:4"));
        window.press("escape", cx);
        assert_eq!(window.find("rule-source").label(), Some("AGENTS.md:3"));
    })
    .unwrap();
}

#[gpui_kit::test]
async fn cancelled_search_and_refresh_cannot_restore_an_excluded_library(cx: &mut TestAppContext) {
    let dir = crate::imports::Fixtures::new();
    let journal = dir.0.join("rollout-excluded.jsonl");
    std::fs::write(
        &journal,
        r#"{"type":"session_meta","payload":{"id":"codex","source":"cli","cwd":"/atelier-exclu"}}
{"type":"event_msg","payload":{"type":"user_message","message":"atelier-exclu"}}
"#,
    )
    .unwrap();
    let (handle, view) = open_fixture(cx, 820., 480., Appearance::default(), 0).await;
    let mut sources = Sources::parse(
        [
            "--codex".into(),
            journal.display().to_string(),
            "--copilot".into(),
            "tests/fixtures/copilot/events.jsonl".into(),
        ]
        .into_iter(),
    )
    .unwrap();
    sources.test_cache = Some(dir.0.join("cache"));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |v, _| {
            v.codex
                .replace_library(sources.clone().open(Harness::Codex));
            v.sources = sources;
        });
        window.render_frame(cx);
        click_label(window, "Projets", cx);
        window.press("ctrl-k", cx);
        window.input("atelier-exclu", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let hits = window
            .within("global-results")
            .find_all_by_role(Role::ListBoxOption);
        assert_eq!(hits.len(), 1);
        assert!(hits[0].label().unwrap().starts_with("Projet"));
        window.click("search-content", cx);
        assert!(window.find("global-results").visible());
        assert!(
            window
                .find("global-status")
                .label()
                .unwrap()
                .contains("Journaux")
        );
        window.click("search-cancel", cx);
        assert!(
            window
                .find("global-status")
                .label()
                .unwrap()
                .contains("annulée")
        );
        window.input("-absent", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("global-results").is_none());
        window.press("escape", cx);
        window.press("ctrl-k", cx);
        window.input("atelier-exclu", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("search-content", cx);
        view.update(cx, |v, _| {
            v.sources = Sources::parse(
                ["--copilot", "tests/fixtures/copilot/events.jsonl"]
                    .map(String::from)
                    .into_iter(),
            )
            .unwrap();
            v.sources.test_cache = Some(dir.0.join("cache"));
        });
        window.press("ctrl-r", cx);
        assert!(window.try_find("global-results").is_none());
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("global-results").is_none());
        window.click("search-content", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("global-results").is_none());
        assert!(
            window
                .find("global-status")
                .label()
                .unwrap()
                .contains("Aucun résultat")
        );
        window.press("escape", cx);
        assert!(view.read(cx).page == Page::Projects);
    })
    .unwrap();
}

#[gpui_kit::test]
async fn journal_search_is_explicit_and_opens_the_exact_agent_message(cx: &mut TestAppContext) {
    let dir = crate::imports::Fixtures::new();
    let file = dir.0.join("events.jsonl");
    let cache = dir.0.join("cache");
    std::fs::write(
        &file,
        r#"{"type":"session.start","timestamp":"2026-10-25T00:30:00Z","data":{"sessionId":"panier","title":"Livraison","cwd":"/atelier"}}
{"type":"user.message","timestamp":"2026-10-25T00:30:00Z","data":{"content":"Vérifie les tests."}}
{"type":"tool.execution_start","timestamp":"2026-10-25T00:30:00Z","data":{"toolCallId":"a","toolName":"bash","arguments":{"command":["cargo","test","saphir"]}}}
{"type":"tool.execution_complete","timestamp":"2026-10-25T00:30:00Z","data":{"toolCallId":"a","success":false,"error":{"message":"saphir absent"}}}
{"type":"user.message","timestamp":"2026-10-25T00:30:00Z","agentId":"calcul","data":{"content":"Premier message"}}
{"type":"assistant.message","timestamp":"2026-10-25T00:30:00Z","agentId":"calcul","data":{"content":"J’ai retrouvé le saphir.","isFinal":true}}
ligne illisible
"#,
    )
    .unwrap();
    let mut sources =
        Sources::parse(["--copilot".into(), file.display().to_string()].into_iter()).unwrap();
    sources.test_cache = Some(cache.clone());
    let (handle, view) = open_fixture(cx, 1080., 620., Appearance::default(), 0).await;
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |v, _| {
            v.sources = sources.clone();
            v.time_zone = jiff::tz::TimeZone::get("Europe/Paris").unwrap();
            for h in Harness::ALL {
                v.browser(h).replace_library(sources.clone().open(h));
            }
        });
        window.render_frame(cx);
        click_label(window, "Accueil", cx);
        window.press("ctrl-k", cx);
        window.input("saphir", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window
                .find("global-status")
                .label()
                .unwrap()
                .contains("Aucun résultat")
        );
        assert!(window.try_find("global-results").is_none());
        window.click("search-content", cx);
        assert!(window.find("search-cancel").visible());
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let hits = window
            .within("global-results")
            .find_all_by_role(Role::ListBoxOption);
        assert_eq!(hits.len(), 3);
        for (hit, kind) in hits.iter().zip(["Commande", "Erreur", "Conversation"]) {
            assert!(hit.label().unwrap().contains(kind));
        }
        let message = hits[2].label().unwrap();
        assert!(
            message.contains("calcul") && message.contains("02:30"),
            "{message}"
        );
        assert!(
            window
                .find("global-status")
                .label()
                .unwrap()
                .contains("incompl")
        );
        click_label(window, message, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(view.read(cx).copilot.agent, Some(0));
        let message = window.find("history-1");
        assert_eq!(message.selected(), Some(true));
        assert!(message.label().unwrap().contains("retrouvé le saphir"));
        window.click("search-back", cx);
        assert!(view.read(cx).page == Page::Home);
        window.click("find-session", cx);
        assert!(window.try_find("global-results").is_none());
        window.press("escape", cx);
        assert!(window.try_find("global-search").is_none());
    })
    .unwrap();
    for restart in [false, true] {
        if restart {
            let _ = sources.clone().open(Harness::Copilot);
        }
        let files = std::fs::read_dir(&cache)
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert!(!files.is_empty());
        for entry in files {
            let contents = std::fs::read_to_string(entry.path()).unwrap();
            assert!(!contents.contains("saphir"));
        }
    }
}

#[gpui_kit::test]
async fn global_search_distinguishes_namesakes_and_restores_the_filtered_view(
    cx: &mut TestAppContext,
) {
    let (handle, view) = open_fixture(cx, 820., 480., Appearance::default(), 2).await;
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |v, _| {
            let sessions = &mut v.codex.library.as_mut().unwrap().sessions;
            sessions[0].title = Some("Panier".into());
            for entry in &mut sessions[2..] {
                entry.title = Some("Échéancier".into());
            }
        });
        window.render_frame(cx);
        window.click("session-search", cx);
        window.input("panier", cx);
    })
    .unwrap();
    cx.run_until_parked();
    for n in 0..2 {
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("ctrl-k", cx);
            window.input("echeancier", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let hits = window
                .within("global-results")
                .find_all_by_role(Role::ListBoxOption);
            assert_eq!(hits.len(), 2);
            assert!(hits[0].label().unwrap().contains("fixture-0"));
            assert!(hits[1].label().unwrap().contains("fixture-1"));
            if n == 1 {
                window.press("down", cx);
            }
            window.press("enter", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(view.read(cx).codex.session, 2 + n);
            assert_eq!(window.find("session-title").label(), Some("Échéancier"));
            window.press("escape", cx);
            assert_eq!(window.find("session-title").label(), Some("Panier"));
            assert_eq!(view.read(cx).codex.query, "panier");
            assert_eq!(view.read(cx).codex.session, 0);
        })
        .unwrap();
    }
}

#[gpui_kit::test]
async fn search_keeps_the_open_session_and_separates_namesakes(cx: &mut TestAppContext) {
    let (handle, view) = open_fixture(cx, 820., 480., Appearance::default(), 2).await;
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |v, _| {
            for entry in &mut v.codex.library.as_mut().unwrap().sessions[2..] {
                entry.title = Some("Résumé du paiement".into());
            }
        });
        window.render_frame(cx);
        window.click("session-search", cx);
        window.input("resume", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window
                .within("session-list")
                .find_all_by_role(Role::ListBoxOption)
                .len(),
            2
        );
        assert_eq!(view.read(cx).codex.session, 0);
        window.input("xyz", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("search-empty").visible());
        window.click("search-clear", cx);
        window.input("PAIEMENT", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(view.read(cx).codex.session, 2);
        window.press("down", cx);
        assert_eq!(view.read(cx).codex.session, 3);
        window.click("search-clear", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, _, cx| {
        assert_eq!(view.read(cx).codex.results.len(), 4);
        assert_eq!(view.read(cx).codex.session, 3);
        assert!(view.read(cx).codex.displayed.is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
async fn colors_are_opt_in_and_precision_follows_keyboard_focus(cx: &mut TestAppContext) {
    for (interface, width, height) in [(0, 820., 480.), (1, 1080., 620.)] {
        let dir = crate::imports::Fixtures::new();
        let path = dir.0.join("appearance.json");
        let (handle, view) =
            open_fixture(cx, width, height, Appearance { interface, code: 0 }, 0).await;
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |v, _| v.preferences = Some(path.clone()));
            window.render_frame(cx);
            assert!(view.read(cx).indicators.colors.is_empty());
            for _ in 0..32 {
                if window.find("summary-consumed").focused() == Some(true) {
                    break;
                }
                window.press("tab", cx);
            }
            assert_eq!(window.find("summary-consumed").focused(), Some(true));
            assert_eq!(
                window.find("exact-summary-consumed").label(),
                window.find("summary-consumed").label()
            );
            window.click("indicator-colors", cx);
            window.click("indicator-next", cx);
            assert_eq!(
                window.find("indicator-name").label(),
                Some("Tokens consommés")
            );
            assert!(view.read(cx).indicators.colors.is_empty());
            window.click("Bleu", cx);
            window.click("indicator-next", cx);
            window.click("Violet", cx);
            assert_eq!(view.read(cx).indicators.colors.len(), 2);
            window.click("indicator-prev", cx);
            activate(window, cx, false, "Neutre");
            let colors = &view.read(cx).indicators.colors;
            assert_eq!(colors.len(), 1);
            assert_eq!(
                colors.get("Pic de contexte"),
                Some(&crate::ui::theme::Tint::Purple)
            );
            window.press("escape", cx);
            click_label(window, "Statistiques", cx);
            window.click("compare-open", cx);
            window.press("space", cx);
            window.press("escape", cx);
            assert!(window.find("compare-clear").visible());
            for _ in 0..8 {
                if window.find("comparison-0-0").focused() == Some(true) {
                    break;
                }
                window.press("tab", cx);
            }
            assert_eq!(
                window.find("exact-comparison-0-0").label(),
                window.find("comparison-0-0").label()
            );
            window.click("indicator-colors", cx);
            for _ in 0..3 {
                window.click("indicator-next", cx);
            }
            assert_eq!(
                window.find("indicator-name").label(),
                Some("Durée observée")
            );
            window.click("Vert", cx);
            window.press("escape", cx);
            window.click("appearance", cx);
            window.click(
                if interface == 0 {
                    "interface-light"
                } else {
                    "interface-dark"
                },
                cx,
            );
            window.press("escape", cx);
            assert_ne!(view.read(cx).appearance.interface, interface);
            assert_eq!(view.read(cx).indicators.colors.len(), 2);
            assert_eq!(
                view.read(cx).indicators.colors.get("Durée observée"),
                Some(&crate::ui::theme::Tint::Green)
            );
            window.hover("comparison-0-0", cx);
            window.render_frame(cx);
            assert_eq!(
                window.find("exact-comparison-0-0").label(),
                window.find("comparison-0-0").label()
            );
        })
        .unwrap();
        cx.run_until_parked();
        assert_eq!(Appearance::load(Some(&path)).1.colors.len(), 2);
    }
}

#[gpui_kit::test]
async fn rtk_presence_is_independent_of_the_warm_index(cx: &mut TestAppContext) {
    use std::{fs, os::unix::fs::PermissionsExt};
    let dir = crate::imports::Fixtures::new();
    let tool = dir.0.join("rtk");
    fs::write(&tool, "faux exécutable").unwrap();
    let journal = dir.0.join("events.jsonl");
    fs::write(&journal, r#"{"type":"session.start","data":{"sessionId":"a","title":"Démo"}}
{"type":"tool.execution_complete","data":{"toolCallId":"a1","success":true,"rtk":{"saved_tokens":0}}}"#).unwrap();
    let mut sources = Sources::parse(
        ["--copilot", journal.to_str().unwrap()]
            .map(str::to_owned)
            .into_iter(),
    )
    .unwrap();
    sources.test_cache = Some(dir.0.join("cache"));
    for (i, mode) in [0o700, 0o600, 0o700].into_iter().enumerate() {
        fs::set_permissions(&tool, fs::Permissions::from_mode(mode)).unwrap();
        let (library, rtk) =
            super::open_library(sources.clone(), Harness::Copilot, Some(dir.0.as_os_str()));
        assert_eq!(rtk, mode == 0o700);
        assert_eq!(library.sessions[0].stats.costs.rtk.value, Some(0));
        if i > 0 {
            assert_eq!(library.cache, crate::imports::CacheStatus::Restored);
        }
        let (handle, view) = open_fixture(cx, 820., 480., Appearance::default(), 0).await;
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |v, _| {
                v.rtk = rtk;
                v.copilot.replace_library(library);
            });
            window.render_frame(cx);
            click_label(window, "Copilot CLI", cx);
            click_label(window, "Statistiques", cx);
            assert_eq!(window.find_by_label("Statistiques").selected(), Some(true));
            if mode == 0o700 {
                assert_eq!(
                    window.find("rtk").label(),
                    Some("Estimation RTK · 0 tokens")
                );
            } else {
                assert!(window.try_find("rtk").is_none());
            }
        })
        .unwrap();
    }
}

#[gpui_kit::test]
async fn detailed_mode_shows_only_supported_rates_and_exact_values(cx: &mut TestAppContext) {
    let dir = crate::imports::Fixtures::new();
    let file = dir.0.join("rollout-rates.jsonl");
    let mut trace = String::from(
        r#"{"type":"thread.started","thread_id":"a","title":"Paiement"}
{"type":"turn.completed","usage":{"input_tokens":1000,"cached_input_tokens":400,"output_tokens":100}}
"#,
    );
    for i in 0..10 {
        trace.push_str(&format!(r#"{{"type":"item.completed","item":{{"type":"command_execution","id":"c{i}","exit_code":{}}}}}
"#, u8::from(i < 2)));
    }
    std::fs::write(&file, trace).unwrap();
    let (handle, view) = open_fixture(cx, 1080., 620., Appearance::default(), 0).await;
    let path = dir.0.join("appearance.json");
    let mut sources = Sources::parse(
        ["--codex", file.to_str().unwrap()]
            .map(str::to_owned)
            .into_iter(),
    )
    .unwrap();
    sources.test_cache = Some(dir.0.join("cache"));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |v, cx| {
            v.preferences = Some(path.clone());
            v.codex
                .replace_library(sources.clone().open(Harness::Codex));
            v.selection_changed(cx);
        });
        window.render_frame(cx);
        let tokens = window.find("summary-consumed");
        assert_eq!(tokens.label(), Some("Tokens consommés · 1100 tokens"));
        window.pointer_move(tokens.bounds().center(), None, cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("exact-summary-consumed").label(),
            Some("Tokens consommés · 1100 tokens")
        );
        window.click("detail-mode", cx);
        assert_eq!(window.find("timeline-expand").label(), Some("Réduire"));
        assert_eq!(
            window.find("failure-rate").label(),
            Some("Taux d’échec · 20 % · 2 / 10 appels terminés")
        );
        assert_eq!(
            window.find("cache-rate").label(),
            Some("Réutilisation du cache · 40 % · 400 / 1000 tokens entrants")
        );
    })
    .unwrap();
    cx.run_until_parked();
    let (appearance, saved) = Appearance::load(Some(&path));
    let (handle, restarted) = open_fixture(cx, 820., 480., appearance, 0).await;
    cx.update_window(handle, |_, window, cx| {
        let warm = sources.open(Harness::Codex);
        assert_eq!(warm.cache, crate::imports::CacheStatus::Restored);
        restarted.update(cx, |v, cx| {
            v.preferences = Some(path.clone());
            v.indicators = saved;
            v.codex.replace_library(warm);
            v.selection_changed(cx);
        });
        window.render_frame(cx);
        assert_eq!(window.find("detail-mode").label(), Some("Mode simple"));
        assert_eq!(
            window.find("failure-rate").label(),
            Some("Taux d’échec · 20 % · 2 / 10 appels terminés")
        );
        window.click("detail-mode", cx);
        assert!(window.try_find("failure-rate").is_none());
        assert!(window.find("timeline").visible());
        assert!(window.find("summary-consumed").visible());
        assert!(restarted.read(cx).codex.displayed.is_none());
    })
    .unwrap();
    cx.run_until_parked();
    assert!(!Appearance::load(Some(&path)).1.detailed);
}

#[gpui_kit::test]
async fn recent_session_opens_five_measures_without_reading_a_diff(cx: &mut TestAppContext) {
    let (handle, view) = open_fixture(cx, 820., 480., Appearance::default(), 0).await;
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        click_label(window, "Accueil", cx);
        window.click("recent-codex", cx);
        assert_eq!(window.find_by_label("Synthèse").selected(), Some(true));
        assert!(view.read(cx).codex.displayed.is_none());
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        for id in [
            "summary-active",
            "summary-consumed",
            "summary-peak",
            "summary-compactions",
            "summary-errors",
            "timeline",
        ] {
            assert!(window.find(id).visible(), "{id}");
        }
        window.click("summary-compactions", cx);
        assert_eq!(window.find_by_label("Statistiques").selected(), Some(true));
        assert!(view.read(cx).codex.displayed.is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
async fn untitled_sessions_never_substitute_an_identifier_for_a_title(cx: &mut TestAppContext) {
    let (handle, _) = open_fixture(cx, 820., 480., Appearance::default(), 1).await;
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let rows = window
            .within("session-list")
            .find_all_by_role(Role::ListBoxOption);
        let labels = rows
            .iter()
            .filter_map(|row| row.label())
            .collect::<Vec<_>>();
        assert!(
            labels
                .iter()
                .any(|label| label.contains("Session sans titre")),
            "{labels:?}"
        );
        assert!(labels.iter().all(|label| !label.contains("fixture-0")));
        assert!(
            labels
                .iter()
                .any(|label| label.contains("Session du ") && label.contains("demo-panier"))
        );
    })
    .unwrap();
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
        assert_eq!(window.find_by_label("Synthèse").selected(), Some(true));
        assert!(window.try_find("next").is_none());
        window.press("end", cx);
        assert_eq!(view.read(cx).codex.session, 1001);
        let rows = window.find_all_by_role(Role::ListBoxOption);
        assert!(rows.len() < 12);
        assert!(rows.iter().any(|r| r.visible()
            && r.selected() == Some(true)
            && r.label().unwrap().starts_with("Session sans titre")));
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
    assert_eq!(window.find_by_label("Synthèse").selected(), Some(true));
    assert_eq!(window.find("session-list").focused(), Some(true));
    click_label(window, "Modifications", cx);
    assert_eq!(window.find("next").disabled(), Some(true));
}

#[gpui_kit::test]
async fn recent_sessions_open_diffs_on_request_and_restore_the_selected_tab(
    cx: &mut TestAppContext,
) {
    let (handle, _) = open_fixture(cx, 1080., 620., Appearance::default(), 0).await;
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find_by_label("Synthèse").selected(), Some(true));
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
        click_label(window, "Synthèse", cx);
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
    load_review(window, cx, report);
}

fn load_review(window: &mut Window, cx: &mut App, report: Option<&str>) {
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
async fn review_separates_harnesses_with_matching_thread_and_edit_ids(cx: &mut TestAppContext) {
    let dir = crate::imports::Fixtures::new();
    let report = dir.0.join("rapport.jsonl");
    let (handle, view) = open_fixture(cx, 1080., 620., Appearance::default(), 0).await;
    cx.update(|cx| load_claude_and_antigravity(&view, cx));
    for (harness, recent, source, edit) in [
        (Harness::Claude, "recent-claude", "claude", "edit-1"),
        (
            Harness::Antigravity,
            "recent-antigravity",
            "antigravity",
            "1-0",
        ),
    ] {
        let observation = |origin: &str, status: &str| {
            serde_json::json!({
                "line": 3, "rule": "Le cœur métier ne doit pas dépendre de l’infrastructure.",
                "source": origin, "thread": "shared", "edit": edit, "snapshot": "v1",
                "proof": {"kind": "check", "id": "test", "status": status}
            })
        };
        let codex = observation("codex", "passed");
        let current = observation(source, "failed");
        std::fs::write(&report, format!("{codex}\n{current}\n")).unwrap();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            open_recent(window, cx, recent, harness.label());
            load_review(window, cx, report.to_str());
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("current-checks").label(), Some("test · Échoué"));
        })
        .unwrap();
    }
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
    let reopen = |window: &mut Window, cx: &mut App| {
        assert!(window.try_find("current-checks").is_none());
        window.click("rules-path", cx);
        window.input("tests/fixtures/review/AGENTS.md", cx);
        window.click("report-path", cx);
        window.input("tests/fixtures/review/ambiguous.jsonl", cx);
        window.click("review-load", cx);
    };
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
        reopen(window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("current-checks").label(),
            Some("Aucun résultat")
        );
        click_label(window, "Sous-agents (2)", cx);
        window.click("agent-track-demo-calcul", cx);
        click_label(window, "Modifications", cx);
        reopen(window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("binding-warning").is_some());
        assert_eq!(
            window.find("current-checks").label(),
            Some("Aucun résultat")
        );
        window.click("agents-back", cx);
        window.click("agent-track-demo-tests", cx);
        click_label(window, "Modifications", cx);
        reopen(window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("current-checks").label(),
            Some("imports · Réussi")
        );
        window.click("agents-back", cx);
        click_label(window, "Modifications", cx);
        reopen(window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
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
const CONDITIONS: &str = include_str!("../../../tests/fixtures/triplet/conditions.jsonl");

#[gpui_kit::test]
async fn before_after_keeps_the_marker_and_explains_the_three_missing_initial_values(
    cx: &mut TestAppContext,
) {
    let dir = crate::imports::Fixtures::new();
    let mut args = Vec::new();
    for (id, hour, end, model, tokens) in [
        ("a", 8, 8, "m", Some(8000)),
        ("b", 9, 9, "m", Some(10000)),
        ("c", 10, 10, "m", Some(12000)),
        ("d", 13, 13, "m", Some(5000)),
        ("e", 14, 14, "m", Some(6000)),
        ("f", 15, 15, "m", Some(7000)),
        ("autre", 8, 8, "v2", Some(90000)),
        ("traverse", 11, 13, "m", Some(90000)),
        ("absent", 9, 9, "m", None),
    ] {
        let path = dir.0.join(format!("{id}.jsonl"));
        let start = serde_json::json!({
            "type":"session.start", "timestamp":format!("2026-12-10T{hour:02}:00:00Z"),
            "data":{"sessionId":id, "cwd":"/atelier", "selectedModel":model}
        });
        let sample = serde_json::json!({
            "type":"session.usage_info", "timestamp":format!("2026-12-10T{end:02}:01:00Z"),
            "data":{"isInitial":tokens.is_some(), "currentTokens":tokens.unwrap_or(90000)}
        });
        let mut lines = format!("{start}\n{sample}\n");
        let before = end < 12;
        for i in 0..if before { 1 } else { 2 } {
            let call = serde_json::json!({
                "type":"tool.execution_start", "timestamp":format!("2026-12-10T{end:02}:02:0{i}Z"),
                "data":{"toolCallId":format!("appel-{i}"), "toolName":"view"}
            });
            let result = serde_json::json!({
                "type":"tool.execution_complete", "timestamp":format!("2026-12-10T{end:02}:02:0{i}Z"),
                "data":{"toolCallId":format!("appel-{i}"), "success":true}
            });
            lines.push_str(&format!("{call}\n{result}\n"));
        }
        for i in 0..if before { 2 } else { 1 } {
            let compact = serde_json::json!({
                "type":"session.compaction_complete", "timestamp":format!("2026-12-10T{end:02}:03:0{i}Z"),
                "data":{"success":true}
            });
            lines.push_str(&format!("{compact}\n"));
        }
        std::fs::write(&path, lines).unwrap();
        args.extend(["--copilot".to_owned(), path.display().to_string()]);
    }
    let (handle, view) = open_fixture(cx, 1080., 800., Appearance::default(), 0).await;
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |v, cx| {
            v.sources = Sources::parse(args.into_iter()).unwrap();
            for harness in Harness::ALL {
                let library = v.sources.clone().load(harness);
                v.browser(harness).replace_library(library);
            }
            v.selection_changed(cx);
        });
        window.render_frame(cx);
        click_label(window, "Accueil", cx);
        window.click("recent-copilot", cx);
        click_label(window, "Statistiques", cx);
        window.click("compare-open", cx);
        window.click("before-after", cx);
        window.click("change-label", cx);
        window.input("Consignes courtes", cx);
        window.click("change-date", cx);
        window.input("2026-12-10T12:00:00Z", cx);
        window.click("change-save", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let text = window.find("change-context").label().unwrap().to_string();
        for expected in ["10 000", "6 000", "−4 000", "−40 %", "3 / 4", "3 / 3"] {
            assert!(text.contains(expected), "{text}");
        }
        let reasons = window
            .find("change-exclusions")
            .label()
            .unwrap()
            .to_string();
        for expected in ["Autre modèle", "À cheval", "Contexte initial inconnu"] {
            assert!(reasons.contains(expected), "{reasons}");
        }
        let repeats = window.find("change-repeats").label().unwrap().to_string();
        assert!(
            repeats.contains("+1 appel") && !repeats.contains('%'),
            "{repeats}"
        );
        let compact = window
            .find("change-compactions")
            .label()
            .unwrap()
            .to_string();
        assert!(
            compact.contains("−1 compactage") && compact.contains("−50 %"),
            "{compact}"
        );
        activate(window, cx, false, "change-free");
        activate(window, cx, false, "before-after");
        assert!(
            window
                .find("change-marker")
                .label()
                .unwrap()
                .contains("Consignes courtes")
        );
        window.click("change-values", cx);
        assert!(
            window
                .find("change-individual")
                .label()
                .unwrap()
                .contains("8 000")
        );
        assert!(
            window
                .find("change-corrections")
                .label()
                .unwrap()
                .contains("hooks requis")
        );
        window.click("change-edit", cx);
        window.click("change-date", cx);
        window.press("ctrl-a", cx);
        window.input("2026-12-11", cx);
        window.click("change-save", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window
                .find("change-marker")
                .label()
                .unwrap()
                .contains("2026-12-11")
        );
        let text = window.find("change-context").label().unwrap().to_string();
        assert!(
            text.contains("Écart indisponible") && !text.contains('%'),
            "{text}"
        );
    })
    .unwrap();
}

#[gpui_kit::test]
async fn only_watched_files_leave_local_fingerprints_and_detection_is_not_a_date(
    cx: &mut TestAppContext,
) {
    let dir = crate::imports::Fixtures::new();
    let config = dir.0.join("AGENTS.md");
    let ignored = dir.0.join("CLAUDE.md");
    let history = dir.0.join("state/changes.json");
    let preferences = dir.0.join("state/appearance.json");
    let journal = dir.0.join("events.jsonl");
    let write_session = || {
        let start = serde_json::json!({
            "type":"session.start", "timestamp":jiff::Timestamp::now().to_string(),
            "data":{"sessionId":"fil-fictif", "cwd":"/atelier", "selectedModel":"modele-test"}
        });
        std::fs::write(&journal, format!("{start}\n")).unwrap();
    };
    write_session();
    std::fs::write(&config, "secret-fictif-1").unwrap();
    std::fs::write(&ignored, "autre-fichier").unwrap();
    let (handle, view) = open_fixture(cx, 1080., 800., Appearance::default(), 0).await;
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |v, _| {
            v.preferences = Some(preferences.clone());
            v.sources =
                Sources::parse(["--copilot".to_owned(), journal.display().to_string()].into_iter())
                    .unwrap();
            v.sources.test_cache = Some(dir.0.join("cache"));
            v.copilot
                .replace_library(v.sources.clone().load(Harness::Copilot));
            v.page = Page::Harness(Harness::Copilot);
        });
        window.render_frame(cx);
        click_label(window, "Statistiques", cx);
        window.click("compare-open", cx);
        window.click("before-after", cx);
        window.click("change-config", cx);
        window.input(config.to_str().unwrap(), cx);
        window.click("change-watch", cx);
    })
    .unwrap();
    cx.run_until_parked();
    let first = std::fs::read_to_string(&history).unwrap();
    assert!(first.contains("fingerprint") && !first.contains("secret-fictif"));
    // Cette session se déroule entre les deux relevés.
    write_session();
    std::fs::write(&config, "secret-fictif-2").unwrap();
    std::fs::write(&ignored, "secret-ignore").unwrap();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("reload", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let label = window.find("change-marker").label().unwrap().to_string();
        for expected in [
            "AGENTS.md",
            "Date du changement inconnue",
            "Relevé le",
            "Détecté le",
        ] {
            assert!(label.contains(expected), "{label}");
        }
        window.click("change-free", cx);
        window.click("before-after", cx);
        window.click("change-run", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window
                .find("change-exclusions")
                .label()
                .unwrap()
                .contains("Intervalle incertain")
        );
    })
    .unwrap();
    let saved = std::fs::read_to_string(&history).unwrap();
    assert_ne!(saved, first);
    for private in [
        "secret-fictif",
        "CLAUDE.md",
        "secret-ignore",
        "fil-fictif",
        "modele-test",
    ] {
        assert!(!saved.contains(private));
    }
    assert_eq!(std::fs::read_to_string(&config).unwrap(), "secret-fictif-2");
    assert!(!preferences.exists());
    let copy = dir.0.join("old.md");
    std::fs::rename(&config, &copy).unwrap();
    std::os::unix::fs::symlink(&ignored, &config).unwrap();
    let (second, reopened) = open_fixture(cx, 1080., 800., Appearance::default(), 0).await;
    cx.update_window(second, |_, _, cx| {
        reopened.update(cx, |v, cx| {
            v.preferences = Some(preferences);
            v.sources.test_cache = Some(dir.0.join("cache"));
            v.reload(cx);
        });
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(second, |_, window, cx| {
        window.render_frame(cx);
        click_label(window, "Statistiques", cx);
        window.click("compare-open", cx);
        window.click("before-after", cx);
        assert!(
            window
                .find("change-marker")
                .label()
                .unwrap()
                .contains("AGENTS.md")
        );
        assert!(window.try_find("change-others").is_none());
    })
    .unwrap();
    assert_eq!(std::fs::read_to_string(history).unwrap(), saved);
}

async fn triplet_fixture(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<AgentReplay>) {
    triplet_from(cx, "tests/fixtures/triplet").await
}

async fn triplet_from(
    cx: &mut TestAppContext,
    path: &str,
) -> (AnyWindowHandle, Entity<AgentReplay>) {
    let (handle, view) = open_fixture(cx, 820., 480., Appearance::default(), 0).await;
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.sources = Sources::parse(["--codex", path].into_iter().map(String::from)).unwrap();
            for harness in Harness::ALL {
                let library = view.sources.clone().load(harness);
                view.browser(harness).replace_library(library);
            }
            view.selection_changed(cx);
        });
        window.render_frame(cx);
        open_recent(window, cx, "recent-codex", "Codex");
    })
    .unwrap();
    (handle, view)
}

fn select_triplet(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        click_label(window, "Statistiques", cx);
        window.click("detail-mode", cx);
        window.click("compare-open", cx);
        for key in ["space", "down", "space", "escape"] {
            window.press(key, cx);
        }
        window.press("tab", cx);
        assert_eq!(window.find("protocol-open").focused(), Some(true));
        window.press("enter", cx);
    })
    .unwrap();
}

async fn open_triplet(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<AgentReplay>) {
    let (handle, view) = triplet_fixture(cx).await;
    select_triplet(cx, handle);
    (handle, view)
}

fn load_conditions(cx: &mut TestAppContext, handle: AnyWindowHandle, path: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.click("protocol-path", cx);
        window.input(path, cx);
        window.click("protocol-load", cx);
    })
    .unwrap();
    cx.run_until_parked();
}

#[gpui_kit::test]
async fn protocol_orders_runs_and_names_each_base_on_a_small_screen(cx: &mut TestAppContext) {
    let (handle, view) = open_triplet(cx).await;
    load_conditions(cx, handle, "tests/fixtures/triplet/conditions.jsonl");
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("Durée observée").label(),
            Some("A 30 s    B 36 s    C 27 s\nB − A  +6 s · +20,0 %    C − B  −9 s · −25,0 %")
        );
        assert!(window.find("Durée observée").visible());
        window.click("before-after", cx);
        window.click("protocol-open", cx);
        assert_eq!(
            window.find("Durée observée").label(),
            Some("A 30 s    B 36 s    C 27 s\nB − A  +6 s · +20,0 %    C − B  −9 s · −25,0 %")
        );
        click_label(window, "Synthèse", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("timeline-start", cx);
        window.click("timeline-next", cx);
        window.click("timeline-compare", cx);
        assert!(window.find("timeline-a").visible());
        click_label(window, "Statistiques", cx);
        assert!(
            window
                .find("Durée observée")
                .label()
                .unwrap()
                .contains("C − B  −9 s")
        );
        window.press("escape", cx);
        assert_eq!(window.find("compare-open").label(), Some("Comparer…"));
        let browser = &view.read(cx).codex;
        assert_eq!(
            browser.library.as_ref().unwrap().sessions[browser.session].id,
            "demo-b"
        );
    })
    .unwrap();
}

#[gpui_kit::test]
async fn protocol_identifies_the_open_report_and_drops_deltas_on_read_error(
    cx: &mut TestAppContext,
) {
    let (handle, _) = open_triplet(cx).await;
    let path = "tests/fixtures/triplet/conditions.jsonl";
    cx.update_window(handle, |_, window, _| {
        assert!(
            window
                .find("protocol-status")
                .label()
                .unwrap()
                .contains("une ligne par fil")
        );
        assert!(
            window
                .find("Durée observée")
                .label()
                .unwrap()
                .contains("Fil 1 36 s")
        );
    })
    .unwrap();
    load_conditions(cx, handle, path);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("protocol-path", cx);
        window.press("end", cx);
        window.input(".missing", cx);
        assert_eq!(window.find("protocol-source").label(), Some(path));
        window.click("protocol-load", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("protocol-error").visible());
        assert!(window.try_find("protocol-source").is_none());
        assert!(
            !window
                .find("Durée observée")
                .label()
                .unwrap()
                .contains("B − A")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
async fn refresh_invalidates_the_triplet_without_caching_its_report(cx: &mut TestAppContext) {
    let dir = crate::imports::Fixtures::new();
    let cache = dir.0.join("cache");
    let (handle, view) = open_triplet(cx).await;
    load_conditions(cx, handle, "tests/fixtures/triplet/conditions.jsonl");
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        view.update(cx, |view, _| view.sources.test_cache = Some(cache.clone()));
        window.click("reload", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window
                .find("Durée observée")
                .label()
                .unwrap()
                .contains("B − A  +6 s")
        );
        view.update(cx, |view, _| {
            let mut sources = Sources::parse(
                [
                    "--codex",
                    "tests/fixtures/triplet/rollout-b.jsonl",
                    "--codex",
                    "tests/fixtures/triplet/rollout-a.jsonl",
                ]
                .into_iter()
                .map(String::from),
            )
            .unwrap();
            sources.test_cache = Some(cache.clone());
            view.sources = sources;
        });
        window.click("reload", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("protocol-status").is_none());
        assert_eq!(window.find("compare-open").label(), Some("Comparer…"));
    })
    .unwrap();
    let index = std::fs::read_to_string(cache.join("codex-v1.json")).unwrap();
    for private in ["conditions.jsonl", "initiale", "base-1", "calcul"] {
        assert!(!index.contains(private));
    }
}

async fn triplet_with_checks(cx: &mut TestAppContext) -> AnyWindowHandle {
    let (handle, _) = triplet_fixture(cx).await;
    cx.update_window(handle, |_, window, cx| {
        window.click("review", cx);
        window.click("rules-path", cx);
        window.input("tests/fixtures/review/AGENTS.md", cx);
        window.click("report-path", cx);
        window.input("tests/fixtures/triplet/checks.jsonl", cx);
        window.click("review-load", cx);
    })
    .unwrap();
    cx.run_until_parked();
    select_triplet(cx, handle);
    handle
}

#[gpui_kit::test]
async fn protocol_rejects_snapshot_bound_to_a_different_edit(cx: &mut TestAppContext) {
    let dir = crate::imports::Fixtures::new();
    let path = dir.0.join("conflict.jsonl");
    std::fs::write(&path, CONDITIONS.replace("b2", "b1")).unwrap();
    let handle = triplet_with_checks(cx).await;
    load_conditions(cx, handle, path.to_str().unwrap());
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window
                .find("protocol-status")
                .label()
                .unwrap()
                .contains("B · Snapshot incompatible")
        );
        assert!(
            !window
                .find("Durée observée")
                .label()
                .unwrap()
                .contains("B − A")
        );
        assert!(!window.find("B").label().unwrap().contains("Réussi"));
    })
    .unwrap();
}

#[gpui_kit::test]
async fn protocol_distinguishes_the_supplied_test_from_other_checks(cx: &mut TestAppContext) {
    let dir = crate::imports::Fixtures::new();
    let path = dir.0.join("other.jsonl");
    let conditions = CONDITIONS
        .replace("calcul", "total")
        .replace(r#""edit":"e2","#, "");
    std::fs::write(&path, conditions).unwrap();
    let handle = triplet_with_checks(cx).await;
    load_conditions(cx, handle, path.to_str().unwrap());
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window
                .find("B")
                .label()
                .unwrap()
                .contains("Édition inconnue pour le snapshot b2")
        );
        let c = window.find("C");
        let text = c.label().unwrap();
        assert!(text.contains("Édition e2 (revue) · Snapshot c2"));
        assert!(text.contains("Test fourni · total · Aucun résultat courant"));
        assert!(text.contains("c2 · calcul · Échoué"));
    })
    .unwrap();
}

#[gpui_kit::test]
async fn protocol_keeps_prior_success_out_of_current_checks(cx: &mut TestAppContext) {
    let handle = triplet_with_checks(cx).await;
    load_conditions(cx, handle, "tests/fixtures/triplet/conditions.jsonl");
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let mut visited = Vec::new();
        for _ in 0..10 {
            for role in ["A", "B", "C"] {
                if window.find(role).visible() && !visited.contains(&role) {
                    visited.push(role);
                }
            }
            window.press("pagedown", cx);
        }
        assert_eq!(visited, ["A", "B", "C"]);
        assert!(
            window
                .find("A")
                .label()
                .unwrap()
                .contains("a2 · lint · Sauté")
        );
        let b = window.find("B");
        let details = b.label().unwrap();
        assert!(details.contains("Modèle du journal · modele-1"));
        assert!(details.contains("Test fourni · calcul"));
        assert!(details.contains("b2 · Aucun résultat courant"));
        assert!(details.contains("Historique\nb1 · calcul · Réussi"));
        assert!(
            window
                .find("C")
                .label()
                .unwrap()
                .contains("c2 · calcul · Échoué")
        );
        window.press("escape", cx);
        assert_eq!(window.find("compare-open").label(), Some("Comparer…"));
    })
    .unwrap();
}

#[gpui_kit::test]
async fn protocol_compares_only_complete_measures_with_the_same_definition(
    cx: &mut TestAppContext,
) {
    let (handle, view) = open_triplet(cx).await;
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, _| {
            for session in &mut view.codex.library.as_mut().unwrap().sessions {
                match session.id.as_str() {
                    "demo-a" => session.stats.input.value = Some(0),
                    "demo-b" => session.stats.output.partial = true,
                    "demo-c" => session.native = false,
                    _ => unreachable!(),
                }
            }
        });
    })
    .unwrap();
    load_conditions(cx, handle, "tests/fixtures/triplet/conditions.jsonl");
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("Tokens en entrée").label(),
            Some("A 0    B 140    C 100\nB − A  +140    C − B  −40 · −28,6 %")
        );
        assert_eq!(
            window.find("Tokens en sortie").label(),
            Some("A 20    B 20 *    C 20")
        );
        assert_eq!(
            window.find("Tours").label(),
            Some("A 1    B 1    C 1\nB − A  Identique")
        );
        assert!(window.find("Erreurs").label().unwrap().contains("A 0"));
    })
    .unwrap();
}

#[gpui_kit::test]
async fn protocol_does_not_compare_an_agent_with_its_parent(cx: &mut TestAppContext) {
    let dir = crate::imports::Fixtures::new();
    for file in ["rollout-a.jsonl", "rollout-b.jsonl"] {
        std::fs::copy(format!("tests/fixtures/triplet/{file}"), dir.0.join(file)).unwrap();
    }
    let child = include_str!("../../../tests/fixtures/triplet/rollout-c.jsonl").replace(
        r#""source":"cli""#,
        r#""thread_source":"subagent","parent_thread_id":"demo-b""#,
    );
    std::fs::write(dir.0.join("rollout-c.jsonl"), child).unwrap();
    let path = dir.0.join("conditions.jsonl");
    let conditions = CONDITIONS.replacen(r#""codex_cli""#, r#""codex_agent","parent":"demo-b""#, 1);
    std::fs::write(&path, conditions).unwrap();
    let (handle, _) = triplet_from(cx, dir.0.to_str().unwrap()).await;
    select_triplet(cx, handle);
    load_conditions(cx, handle, path.to_str().unwrap());
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("Durée observée").label(),
            Some("A 30 s    B 36 s    C 27 s\nB − A  +6 s · +20,0 %")
        );
        assert!(
            window
                .find("protocol-status")
                .label()
                .unwrap()
                .contains("C et B · Périmètres différents")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
async fn declared_model_cannot_override_a_mixed_thread(cx: &mut TestAppContext) {
    let dir = crate::imports::Fixtures::new();
    let path = dir.0.join("conditions.jsonl");
    std::fs::write(
        &path,
        CONDITIONS.replacen(r#""variant":"C""#, r#""variant":"C","model":"modele-1""#, 1),
    )
    .unwrap();
    let (handle, view) = open_triplet(cx).await;
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, _| {
            let sessions = &mut view.codex.library.as_mut().unwrap().sessions;
            let c = sessions.iter_mut().find(|s| s.id == "demo-c").unwrap();
            c.models.insert("modele-2".into());
        });
    })
    .unwrap();
    load_conditions(cx, handle, path.to_str().unwrap());
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window
                .find("protocol-status")
                .label()
                .unwrap()
                .contains("C · Plusieurs modèles")
        );
        assert!(
            !window
                .find("Durée observée")
                .label()
                .unwrap()
                .contains("B − A")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
async fn incompatible_or_unknown_conditions_keep_values_but_suspend_deltas(
    cx: &mut TestAppContext,
) {
    let dir = crate::imports::Fixtures::new();
    let path = dir.0.join("conditions.jsonl");
    let (handle, _) = open_triplet(cx).await;
    for (i, (from, to, warning)) in [
        (
            r#""task":"prix""#,
            r#""task":"autre""#,
            "C · Tâche différente",
        ),
        (
            r#""task":"prix""#,
            r#""task":"prix","model":"autre""#,
            "C · Modèle incompatible",
        ),
        ("base-1", "base-2", "C · Révision initiale différente"),
        (
            r#""initiale","test""#,
            r#""autre","test""#,
            "B · Consigne différente de A",
        ),
        ("calcul", "autre", "C · Test différent de B"),
        (r#""no_test":true,"#, "", "A · Test fourni inconnu"),
        (
            r#""revision":"base-1","#,
            "",
            "C · Révision initiale inconnue",
        ),
        ("courte", "initiale", "C · Consigne identique à A"),
        (
            r#""variant":"C""#,
            r#""variant":"B""#,
            "Variante B en double",
        ),
        ("demo-c", "demo-b", "demo-b · Déclarations multiples"),
        (r#""task":"prix""#, r#""task":" ""#, "Tâche inconnue"),
        (
            r#""edit":"e2""#,
            r#""edit":"absent""#,
            "C · Édition absente",
        ),
        (
            r#""snapshot":"c2""#,
            r#""snapshot":null"#,
            "C · Snapshot inconnu",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        std::fs::write(&path, CONDITIONS.replacen(from, to, 1)).unwrap();
        if i == 0 {
            load_conditions(cx, handle, path.to_str().unwrap());
        } else {
            cx.update_window(handle, |_, window, cx| window.click("protocol-load", cx))
                .unwrap();
            cx.run_until_parked();
        }
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let status = window.find("protocol-status");
            let text = status.label().unwrap();
            assert!(text.contains(warning), "{warning} absent de {text}");
            let duration = window.find("Durée observée");
            let values = duration.label().unwrap();
            assert!(!values.contains('−'));
            assert!(values.contains("36 s"));
        })
        .unwrap();
    }
}

fn unread(path: &std::path::Path, body: &str) {
    use std::{fs, time::SystemTime};
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
    let times = fs::FileTimes::new().set_accessed(SystemTime::UNIX_EPOCH);
    fs::File::open(path).unwrap().set_times(times).unwrap();
}

fn was_read(path: &std::path::Path) -> bool {
    path.metadata().unwrap().accessed().unwrap() > std::time::SystemTime::UNIX_EPOCH
}

#[gpui_kit::test]
async fn only_the_clicked_session_reads_one_local_document(cx: &mut TestAppContext) {
    use std::fs;

    let dir = crate::imports::Fixtures::new();
    let profile = dir.0.join(".codex");
    let cwd = dir.0.join("projet/src");
    let local = cwd.join("AGENTS.md");
    let global = profile.join("AGENTS.md");
    let parent = dir.0.join("projet/AGENTS.md");
    let other = dir.0.join("autre/AGENTS.md");
    let referenced = cwd.join("regles.md");
    let linked = cwd.join("suite.md");
    fs::create_dir_all(profile.join("sessions")).unwrap();
    fs::create_dir_all(dir.0.join("projet/.git")).unwrap();
    unread(
        &local,
        "- Règle privée\n@AGENTS.md\n@regles.md\n[Suite](suite.md)",
    );
    unread(
        &global,
        "- Règle privée\n- Toujours signer les commits.\n- Ne jamais signer les commits.",
    );
    unread(&parent, "- Règle parente");
    unread(&other, "- Autre projet");
    unread(&referenced, "@AGENTS.md");
    unread(&linked, "- Ne pas lire");
    let journal = |path: &std::path::Path| {
        CLI.replace(
            r#""source":"cli""#,
            &format!(r#""source":"cli","cwd":"{}""#, path.display()),
        )
    };
    // Comme à l’import, un événement avant l’en-tête ne masque pas la session.
    fs::write(
        profile.join("sessions/rollout-a.jsonl"),
        format!("{{\"type\":\"event_msg\"}}\n{}", journal(&cwd)),
    )
    .unwrap();
    fs::write(
        profile.join("sessions/rollout-b.jsonl"),
        journal(other.parent().unwrap())
            .replace("demo-terminal", "autre-fil")
            .replace("09:15", "08:15"),
    )
    .unwrap();
    let cache = dir.0.join("cache");
    let mut sources =
        Sources::parse(["--codex".into(), profile.display().to_string()].into_iter()).unwrap();
    sources.test_cache = Some(cache.clone());
    let (handle, view) = open_fixture(cx, 1080., 620., Appearance::default(), 0).await;
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.sources = sources;
            view.codex
                .replace_library(view.sources.clone().open(Harness::Codex));
            view.selection_changed(cx);
            window.focus(&view.list_focus, cx);
        });
        window.render_frame(cx);
        window.press("down", cx);
        window.press("up", cx);
        window.press("enter", cx);
        window.click("reload", cx);
    })
    .unwrap();
    cx.run_until_parked();
    let untouched = || {
        for path in [&global, &parent, &other, &referenced, &linked] {
            assert!(!was_read(path), "{}", path.display());
        }
    };
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        click_label(window, "Accueil", cx);
        for _ in 0..12 {
            if window.find("recent-codex").focused() == Some(true) {
                break;
            }
            window.press("tab", cx);
        }
        assert_eq!(window.find("recent-codex").focused(), Some(true));
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    untouched();
    assert!(!was_read(&local));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        open_recent(window, cx, "recent-codex", "Codex");
        window.click("review", cx);
    })
    .unwrap();
    cx.run_until_parked();
    untouched();
    assert!(was_read(&local));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window
                .find("rule-source")
                .label()
                .unwrap()
                .contains("Détectée localement")
        );
        assert_eq!(
            window.find("transmission").label(),
            Some("Transmission inconnue")
        );
        assert_eq!(
            window.find("compliance").label(),
            Some("Conformité non évaluée")
        );
        assert_eq!(
            window.find("current-checks").label(),
            Some("Aucun résultat")
        );
        assert!(
            window
                .find_by_label(&format!("Projet · {}", parent.display()))
                .visible()
        );
        window.click("rules-path", cx);
        window.press("shift-tab", cx);
        assert_eq!(
            window
                .find_by_label(&format!("Globale · {}", global.display()))
                .focused(),
            Some(true)
        );
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(was_read(&global));
    assert!(!was_read(&parent));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("review-document").label(), global.to_str());
        window.click("audit-toggle", cx);
        let matches = window.find("rule-comparison").label().unwrap().to_owned();
        for expected in [
            "Répétition",
            "Portées à vérifier",
            &format!("Globale · {}:1", global.display()),
            &format!("Projet · {}:1", local.display()),
        ] {
            assert!(matches.contains(expected), "{matches}");
        }
        window.click("rule-next", cx);
        let conflict = window.find("rule-comparison").label().unwrap().to_owned();
        assert!(conflict.contains("Contradiction"));
        for line in [2, 3] {
            assert!(conflict.contains(&format!("{}:{line}", global.display())));
        }
        assert!(!was_read(&referenced) && !was_read(&linked));
        click_label(window, &format!("Projet · {}", parent.display()), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("review-document").label(), parent.to_str());
        window.click("ignore-rules", cx);
        assert!(window.try_find("rule-source").is_none());
        window.click("rules-path", cx);
        window.input("tests/fixtures/review/AGENTS.md", cx);
        window.press("tab", cx);
        window.press("tab", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("rule-source").label(), Some("AGENTS.md:3"));
        // Quitter le second fil avant le retour de la détection.
        let rows = window.find_all_by_role(Role::ListBoxOption);
        let second = rows
            .iter()
            .find(|r| r.label().unwrap().ends_with("autre-fil"))
            .unwrap()
            .label()
            .unwrap()
            .to_owned();
        click_label(window, &second, cx);
        window.press("up", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("rule-source").is_none());
        assert!(window.try_find("ignore-rules").is_none());
        // Un choix manuel fait avant le retour de la détection reste prioritaire.
        open_recent(window, cx, "recent-codex", "Codex");
        window.click("rules-path", cx);
        window.input("tests/fixtures/review/AGENTS.md", cx);
        window.click("review-load", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("rule-source").label(), Some("AGENTS.md:3"));
    })
    .unwrap();
    let index = fs::read_to_string(cache.join("codex-v1.json")).unwrap();
    assert!(!index.contains("Règle privée") && !index.contains("AGENTS.md"));
}

#[gpui_kit::test]
async fn untrusted_session_directories_cannot_authorize_instructions(cx: &mut TestAppContext) {
    use std::{fs, os::unix::fs::symlink};

    let dir = crate::imports::Fixtures::new();
    let home = dir.0.join("profil");
    let profile = home.join(".codex");
    let outside = dir.0.join("externe");
    let forbidden = outside.join("AGENTS.md");
    let global = profile.join("AGENTS.md");
    unread(&forbidden, "- Privé");
    unread(&global, "- Globale");
    fs::create_dir_all(profile.join("sessions")).unwrap();
    fs::create_dir_all(home.join("projet")).unwrap();
    symlink(&outside, home.join("lien")).unwrap();
    symlink(&forbidden, home.join("projet/AGENTS.md")).unwrap();
    let (handle, view) = open_fixture(cx, 820., 480., Appearance::default(), 0).await;
    for path in [
        &outside,
        &home.join("../externe"),
        &home.join("lien"),
        &home.join("projet"),
    ] {
        fs::write(
            profile.join("sessions/rollout-test.jsonl"),
            CLI.replace(
                r#""source":"cli""#,
                &format!(r#""source":"cli","cwd":"{}""#, path.display()),
            ),
        )
        .unwrap();
        let sources =
            Sources::parse(["--codex".into(), profile.display().to_string()].into_iter()).unwrap();
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, _| {
                view.codex
                    .replace_library(sources.clone().load(Harness::Codex));
                view.sources = sources;
            });
            window.render_frame(cx);
            open_recent(window, cx, "recent-codex", "Codex");
            if window.find("review").label() == Some("Règles") {
                window.click("review", cx);
            }
        })
        .unwrap();
        cx.run_until_parked();
        assert!(!was_read(&forbidden) && !was_read(&global));
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("rule-source").is_none());
            assert!(window.find("rules-path").visible());
            assert!(
                window
                    .find_by_label(&format!("Globale · {}", global.display()))
                    .visible()
            );
        })
        .unwrap();
    }
    // Changer le fichier entre sa proposition et le choix ne doit pas contourner le périmètre.
    fs::rename(&global, profile.join("avant.md")).unwrap();
    symlink(&forbidden, &global).unwrap();
    cx.update_window(handle, |_, window, cx| {
        click_label(window, &format!("Globale · {}", global.display()), cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(!was_read(&forbidden));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("review-error").visible());
        assert_ne!(window.find("review-load").disabled(), Some(true));
    })
    .unwrap();
}

#[gpui_kit::test]
async fn copilot_prefers_local_agents_and_never_reuses_a_report_for_another_source(
    cx: &mut TestAppContext,
) {
    use std::fs;

    let dir = crate::imports::Fixtures::new();
    let sessions = dir.0.join(".copilot/session-state");
    let cwd = dir.0.join("projet/src");
    let agents = cwd.join("AGENTS.md");
    let claude = cwd.join("CLAUDE.md");
    let nested = dir.0.join("projet/.claude/CLAUDE.md");
    let rules = include_str!("../../../tests/fixtures/review/AGENTS.md");
    for path in [&agents, &claude, &nested] {
        unread(path, rules);
    }
    fs::create_dir_all(dir.0.join("projet/.git")).unwrap();
    fs::create_dir_all(sessions.join("facturation")).unwrap();
    let journal = include_str!("../../../tests/fixtures/copilot/events.jsonl").replace(
        r#""sessionId":"exemple-facturation""#,
        &format!(
            r#""sessionId":"exemple-facturation","context":{{"cwd":"{}"}}"#,
            cwd.display()
        ),
    );
    fs::write(sessions.join("facturation/events.jsonl"), journal).unwrap();
    let sources =
        Sources::parse(["--copilot".into(), sessions.display().to_string()].into_iter()).unwrap();
    let (handle, view) = open_fixture(cx, 1080., 700., Appearance::default(), 0).await;
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, _| {
            view.copilot
                .replace_library(sources.clone().load(Harness::Copilot));
            view.sources = sources;
        });
        window.render_frame(cx);
        click_label(window, "Copilot CLI", cx);
        click_label(window, "Modifications", cx);
        window.click("review", cx);
        assert!(!was_read(&agents));
        let label = window.find_all_by_role(Role::ListBoxOption)[0]
            .label()
            .unwrap()
            .to_owned();
        click_label(window, &label, cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(was_read(&agents));
    assert!(!was_read(&claude) && !was_read(&nested));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window
                .find_by_label(&format!("Projet · {}", nested.display()))
                .visible()
        );
        window.click("report-path", cx);
        window.input("tests/fixtures/review/report.jsonl", cx);
        window.click("review-load", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("current-checks").label(),
            Some("frontières · Réussi")
        );
        // Réouvrir le même fichier modifié avec l'ancien rapport.
        fs::write(
            &agents,
            "# Architecture\n\n- Ne jamais modifier Cargo.toml.",
        )
        .unwrap();
        window.click("report-path", cx);
        window.input("tests/fixtures/review/report.jsonl", cx);
        window.click("review-load", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("report-warning").is_some());
        assert_eq!(
            window.find("current-checks").label(),
            Some("Aucun résultat")
        );
        click_label(window, &format!("Projet · {}", claude.display()), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("review-document").label(), claude.to_str());
        assert_eq!(
            window.find("current-checks").label(),
            Some("Aucun résultat")
        );
        assert_eq!(
            window.find("transmission").label(),
            Some("Transmission inconnue")
        );
        // Le même rapport ne peut pas attester deux documents différents du fil.
        window.click("report-path", cx);
        window.input("tests/fixtures/review/report.jsonl", cx);
        window.click("review-load", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("current-checks").label(),
            Some("Aucun résultat")
        );
        assert!(
            window
                .find("review-error")
                .label()
                .unwrap()
                .contains("autre source")
        );
        unread(&claude, rules);
        fs::rename(&agents, cwd.join("ancien.md")).unwrap();
        open_recent(window, cx, "recent-copilot", "Copilot CLI");
    })
    .unwrap();
    cx.run_until_parked();
    assert!(was_read(&claude) && !was_read(&nested));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("review-document").label(), claude.to_str());
    })
    .unwrap();
}

#[gpui_kit::test]
async fn wsl_recent_and_selected_thread_keep_their_own_sources(cx: &mut TestAppContext) {
    use std::{env, fs, os::unix::fs::PermissionsExt, path::PathBuf, process::Command};

    let Some(root) = env::var_os("AGENT_REPLAY_TEST_UI_WSL") else {
        let dir = crate::imports::Fixtures::new();
        let status = Command::new(env::current_exe().unwrap())
            .args([
                "--exact",
                "ui::sessions::interaction::wsl_recent_and_selected_thread_keep_their_own_sources",
            ])
            .env_clear()
            .env("HOME", dir.0.join("linux"))
            .env("USERPROFILE", dir.0.join("mnt/c/Users/Ada"))
            .env("WSL_DISTRO_NAME", "test")
            .env("XDG_CACHE_HOME", dir.0.join("cache"))
            .env("AGENT_REPLAY_TEST_DRIVES", dir.0.join("mnt"))
            .env("AGENT_REPLAY_TEST_UI_WSL", &dir.0)
            .status()
            .unwrap();
        assert!(status.success());
        return;
    };
    let root = PathBuf::from(root);
    let local = root.join("linux/.codex/sessions");
    let windows = root.join("mnt/c/Users/Ada/.codex/archived_sessions");
    let copy = windows.join("rollout-copy.jsonl");
    let bin = root.join("linux/.local/bin/codex");
    fs::create_dir_all(bin.parent().unwrap()).unwrap();
    fs::write(&bin, "simulation").unwrap();
    fs::set_permissions(bin, fs::Permissions::from_mode(0o700)).unwrap();
    fs::copy(
        root.join("linux/.local/bin/codex"),
        root.join("linux/.local/bin/copilot"),
    )
    .unwrap();
    fs::create_dir_all(&local).unwrap();
    fs::create_dir_all(&windows).unwrap();
    fs::write(local.join("rollout-original.jsonl"), CLI).unwrap();
    fs::write(&copy, CLI).unwrap();
    fs::write(
        local.join("rollout-agent.jsonl"),
        include_str!("../../../tests/fixtures/codex/sessions/2026/12/10/rollout-taxes.jsonl")
            .replace("demo-panier", "recent"),
    )
    .unwrap();
    fs::write(
        windows.join("rollout-latest.jsonl"),
        CLI.replace("demo-terminal", "recent")
            .replace(r#""source":"cli""#, r#""source":"cli","cwd":"/a/atelier""#)
            .replace("2026-12-10", "2026-12-11"),
    )
    .unwrap();
    for (interface, mouse) in [(0, true), (1, false), (0, false), (1, true)] {
        let (handle, view) = open_fixture(
            cx,
            820.,
            480.,
            Appearance {
                interface,
                code: interface,
            },
            0,
        )
        .await;
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |v, cx| {
                v.sources = Sources::default();
                v.preferences =
                    Some(root.join(format!("settings-{interface}-{mouse}/appearance.json")));
                v.page = Page::Home;
                v.reload(cx);
            });
            window.render_frame(cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let recent = window.find("recent-codex");
            let label = recent.label().unwrap();
            let empty = window.find("recent-copilot");
            assert!(
                empty
                    .label()
                    .unwrap()
                    .contains("Installé · WSL · Aucune session")
            );
            for expected in [
                "Installé · WSL",
                "Journaux · WSL + Windows",
                "Codex CLI · Windows",
            ] {
                assert!(label.contains(expected), "{label}");
            }
            assert!(recent.bounds().right() <= px(820.));
            activate(window, cx, mouse, "recent-codex");
            let rows = window
                .within("session-list")
                .find_all_by_role(Role::ListBoxOption);
            assert_eq!(rows.len(), 2);
            assert_eq!(rows[0].selected(), Some(true));
            assert!(rows[0].label().unwrap().contains("Codex CLI · Windows"));
            let copied = rows[1].label().unwrap().to_owned();
            assert!(copied.contains("Codex CLI · WSL + Windows"));
            if mouse {
                click_label(window, "Sous-agents (1)", cx);
                let agents = window
                    .within("agent-list")
                    .find_all_by_role(Role::ListBoxOption);
                assert!(agents[0].label().unwrap().ends_with(" · Windows"));
                assert!(agents[1].label().unwrap().ends_with(" · WSL"));
                click_label(window, &copied, cx);
                click_label(window, "Modifications", cx);
            } else {
                window.press("down", cx);
                window.press("tab", cx);
                window.press("right", cx);
                window.press("enter", cx);
            }
        })
        .unwrap();
        cx.run_until_parked();
        for (step, expected) in ["WSL + Windows", "WSL", "WSL + Windows"]
            .into_iter()
            .enumerate()
        {
            cx.update_window(handle, |_, window, cx| {
                window.render_frame(cx);
                let rows = window
                    .within("session-list")
                    .find_all_by_role(Role::ListBoxOption);
                assert_eq!(rows.len(), 2);
                assert_eq!(rows[1].selected(), Some(true));
                let label = rows[1].label().unwrap();
                assert!(
                    label.contains(&format!("Codex CLI · {expected}, 1 édition")),
                    "{label}"
                );
                assert!(label.contains("demo-terminal"));
                assert!(window.find_by_label("Lignes du diff").visible());
                match step {
                    0 => fs::remove_file(&copy).unwrap(),
                    1 => fs::write(&copy, CLI).unwrap(),
                    _ => return,
                }
                window.press("ctrl-r", cx);
            })
            .unwrap();
            cx.run_until_parked();
        }
        cx.update_window(handle, |_, window, cx| {
            click_label(window, "Projets", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            click_label(window, "Sans projet", cx);
            let copied = project_rows(window).remove(0);
            assert!(copied.contains("demo-terminal") && copied.contains("WSL + Windows"));
            click_label(window, &copied, cx);
            activate(window, cx, mouse, "project-assign");
            if mouse {
                click_label(window, "/a/atelier", cx);
            } else {
                window.press("end", cx);
                window.press("enter", cx);
            }
            window.click("projects-back", cx);
            click_label(window, "/a/atelier", cx);
        })
        .unwrap();
        cx.run_until_parked();
        for (step, system) in ["WSL + Windows", "WSL", "WSL + Windows"]
            .into_iter()
            .enumerate()
        {
            cx.update_window(handle, |_, window, cx| {
                window.render_frame(cx);
                let rows = project_rows(window);
                assert_eq!(rows.len(), 2);
                assert!(rows[1].contains("demo-terminal") && rows[1].contains("manuel"));
                assert!(
                    rows[1].contains(&format!("Codex CLI · {system},")),
                    "{rows:?}"
                );
                match step {
                    0 => fs::remove_file(&copy).unwrap(),
                    1 => fs::write(&copy, CLI).unwrap(),
                    _ => return,
                }
                window.press("ctrl-r", cx);
            })
            .unwrap();
            cx.run_until_parked();
        }
        let account = root.join("mnt/c/Users/Ada");
        let offline = root.join("offline");
        fs::rename(&account, &offline).unwrap();
        cx.update_window(handle, |_, window, cx| {
            click_label(window, "Accueil", cx);
            window.press("ctrl-r", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(
                window
                    .find("windows-unavailable")
                    .label()
                    .unwrap()
                    .contains("au lancement")
            );
            assert!(
                window
                    .find("recent-codex")
                    .label()
                    .unwrap()
                    .contains("Codex CLI · WSL")
            );
            fs::rename(&offline, &account).unwrap();
            window.click("reload-all", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("windows-unavailable").is_none());
            assert!(
                window
                    .find("recent-codex")
                    .label()
                    .unwrap()
                    .contains("Codex CLI · Windows")
            );
        })
        .unwrap();
    }
}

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
        assert!(
            window
                .find("recent-codex")
                .label()
                .unwrap()
                .ends_with(" · demo-terminal")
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
        assert_eq!(window.find_by_label("Synthèse").selected(), Some(true));
    })
    .unwrap();
}

#[gpui_kit::test]
async fn menu_hover_focus_and_selection_in_both_themes(cx: &mut TestAppContext) {
    for (interface, checked, other) in [
        (0, "interface-dark", "interface-light"),
        (1, "interface-light", "interface-dark"),
    ] {
        let appearance = Appearance { interface, code: 0 };
        let (handle, _) = open_fixture(cx, 820., 480., appearance, 0).await;
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let p = crate::ui::Palette::current(cx);
            let center = |window: &Window, id: &'static str| {
                window
                    .find(id)
                    .bounds()
                    .center()
                    .scale(window.scale_factor())
            };
            let filled = |window: &Window, id: &'static str, color| {
                let center = center(window, id);
                window
                    .painted_quads()
                    .iter()
                    .any(|q| q.bounds.contains(&center) && q.background.as_solid() == Some(color))
            };
            let outlined = |window: &Window, id: &'static str| {
                let center = center(window, id);
                window.painted_quads().iter().any(|q| {
                    q.bounds.contains(&center)
                        && q.border_color == p.focus
                        && q.border_widths.top.0 > 0.
                })
            };
            window.click("home", cx);
            window.hover("demos", cx);
            assert!(filled(window, "demos", p.hover));
            assert_eq!(window.find("home").selected(), Some(true));
            window.press("right", cx);
            assert_eq!(window.find("copilot").focused(), Some(true));
            assert!(filled(window, "home", p.selected));
            assert!(outlined(window, "copilot"));
            assert!(!outlined(window, "home"));
            window.press("enter", cx);
            assert_eq!(window.find("copilot").selected(), Some(true));

            click_label(window, "Modifications", cx);
            let stats = window.find_by_label("Statistiques").bounds().center();
            window.pointer_move(stats, None, cx);
            assert_eq!(window.find_by_label("Modifications").selected(), Some(true));
            window.press("right", cx);
            assert_eq!(window.find_by_label("Statistiques").focused(), Some(true));
            assert_eq!(window.find_by_label("Modifications").selected(), Some(true));
            window.press("enter", cx);
            assert_eq!(window.find_by_label("Statistiques").selected(), Some(true));

            window.click("appearance", cx);
            assert!(filled(window, "appearance", p.selected));
            window.hover(other, cx);
            assert!(filled(window, other, p.hover));
            assert_eq!(window.find(checked).checked(), Some(true));
            window.press("escape", cx);
            assert_eq!(window.find("appearance").focused(), Some(true));
            window.press("enter", cx);
            assert_eq!(window.find("appearance").expanded(), Some(true));
            assert!(outlined(window, "appearance"));
            window.press("tab", cx);
            assert_eq!(window.find(checked).focused(), Some(true));
            assert!(outlined(window, checked));
            window.press("tab", cx);
            assert_eq!(window.find("code-dark").focused(), Some(true));
            assert!(outlined(window, "code-dark"));
            window.click("close", cx);
        })
        .unwrap();
    }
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
        assert_eq!(window.find("detail-mode").focused(), Some(true));
        window.press("tab", cx);
        assert_eq!(window.find("indicator-colors").focused(), Some(true));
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

#[gpui_kit::test]
async fn hooks_are_independent_and_a_confirmed_sequence_survives_suspension(
    cx: &mut TestAppContext,
) {
    use crate::imports::activity::corrections::tests::invoke;
    use serde_json::{Value, json};
    use std::fs;

    let dir = crate::imports::Fixtures::new();
    let journal = dir.0.join("demo.jsonl");
    let prefs = dir.0.join("agent-replay/appearance.json");
    let config = dir.0.join("agent-replay/hooks/claude.json");
    let request = json!({"sessionId":"demo","cwd":"/demo/a","timestamp":"2025-01-01T00:00:00Z",
        "type":"user","message":{"content":"exemple"}});
    fs::write(&journal, request.to_string()).unwrap();
    let sources =
        Sources::parse(["--claude".into(), journal.display().to_string()].into_iter()).unwrap();
    let (handle, view) = open_fixture(cx, 1280., 1100., Appearance::default(), 0).await;
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |v, _| {
            v.preferences = Some(prefs);
            v.claude
                .replace_library(sources.clone().load(Harness::Claude));
        });
        window.render_frame(cx);
        click_label(window, "Accueil", cx);
        click_label(window, "Claude Code", cx);
    })
    .unwrap();
    cx.run_until_parked();
    let click = |cx: &mut TestAppContext, id: &'static str| {
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click(id, cx);
        })
        .unwrap();
        cx.run_until_parked();
    };
    click(cx, "timeline-expand");
    click(cx, "timeline-hooks");
    assert!(!config.exists());
    click(cx, "hooks-PostToolUseFailure");
    let settings: Value = serde_json::from_slice(&fs::read(&config).unwrap()).unwrap();
    assert_eq!(settings.as_array().unwrap().len(), 1);
    let start = settings[0]["start"].as_u64().unwrap();
    let mut log = vec![request.to_string()];
    let records = dir.0.join(format!("agent-replay/hooks/{start}-demo.jsonl"));
    for id in ["a", "b"] {
        let stamp = jiff::Timestamp::now();
        for (role, block) in [
            (
                "assistant",
                json!({"type":"tool_use","id":id,"name":"Bash","input":{"command":"exemple"}}),
            ),
            (
                "user",
                json!({"type":"tool_result","tool_use_id":id,"is_error":true,"content":"erreur"}),
            ),
        ] {
            log.push(
                json!({"sessionId":"demo","cwd":"/demo/a","timestamp":stamp.to_string(),
                "type":role,"message":{"content":[block]}})
                .to_string(),
            );
        }
        invoke(&dir.0, "/demo/a", "PostToolUseFailure", id);
    }
    fs::write(&journal, log.join("\n")).unwrap();
    let data = fs::read_to_string(&records).unwrap();
    assert_eq!(data.lines().count(), 2);
    eprintln!("GPUI ouvert · 2 dépôts · {} octets", data.len());
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |v, cx| {
            v.claude.replace_library(sources.load(Harness::Claude));
            v.selection_changed(cx);
        });
    })
    .unwrap();
    cx.run_until_parked();
    click(cx, "timeline-hooks");
    click(cx, "hook-event-0-1");
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window
                .find("timeline-summary")
                .label()
                .unwrap()
                .contains("erreur")
        );
    })
    .unwrap();
    click(cx, "timeline-hooks");
    click(cx, "hook-confirm-0");
    click(cx, "hooks-PostToolUseFailure");
    for id in ["a", "b"] {
        invoke(&dir.0, "/demo/a", "PostToolUseFailure", id);
    }
    assert_eq!(fs::read_to_string(&records).unwrap(), data);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("hooks-PostToolUseFailure").label(),
            Some("Reprendre")
        );
        assert_eq!(
            window.find("hook-confirm-0").label(),
            Some("Annuler le choix")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
async fn hooks_use_the_native_project_and_event_for_codex_and_copilot(cx: &mut TestAppContext) {
    use crate::imports::activity::corrections::tests::native;
    use serde_json::json;

    let dir = crate::imports::Fixtures::new();
    let (handle, view) = open_fixture(cx, 1280., 1100., Appearance::default(), 0).await;
    for (harness, name, hook, request) in [
        (
            Harness::Codex,
            "codex",
            "PreToolUse",
            json!({"type":"event_msg","payload":{"type":"user_message","message":"exemple"}}),
        ),
        (
            Harness::Copilot,
            "copilot",
            "PostToolUseFailure",
            json!({"type":"user.message","data":{"content":"exemple"}}),
        ),
    ] {
        let (library, _) = native(&dir.0, harness, vec![(1, request)]);
        let config = dir.0.join(format!("agent-replay/hooks/{name}/{name}.json"));
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |v, _| {
                v.preferences = Some(dir.0.join("agent-replay/appearance.json"));
                v.browser(harness).replace_library(library);
            });
            window.render_frame(cx);
            click_label(window, "Accueil", cx);
            click_label(window, harness.label(), cx);
        })
        .unwrap();
        cx.run_until_parked();
        let click = |cx: &mut TestAppContext, id: &'static str| {
            cx.update_window(handle, |_, window, cx| {
                window.render_frame(cx);
                window.click(id, cx);
            })
            .unwrap();
            cx.run_until_parked();
        };
        click(cx, "timeline-expand");
        click(cx, "timeline-hooks");
        assert!(!config.exists());
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let label = window.find("hooks-project").label().unwrap().to_owned();
            assert!(label.contains(harness.label()) && label.contains("/demo/a"));
            window.click(
                if harness == Harness::Codex {
                    "hooks-PreToolUse"
                } else {
                    "hooks-PostToolUseFailure"
                },
                cx,
            );
        })
        .unwrap();
        cx.run_until_parked();
        let settings: serde_json::Value =
            serde_json::from_slice(&std::fs::read(config).unwrap()).unwrap();
        assert_eq!(settings[0]["hook"], hook);
        assert_eq!(settings[0]["project"], "/demo/a");
        click(cx, "hooks-back");
        click(cx, "timeline-expand");
    }
}
