use gpui_kit::{
    Context, Div, Entity,
    component::{
        Disableable, Sizable,
        button::Button,
        input::{Input, InputState},
    },
    div,
    prelude::*,
};

use super::{
    AgentReplay, Column, LABELS, Palette, comparable, difference, format_metric, heading, models,
    picker_button, quit_button, row,
};
use crate::{
    imports::local_path,
    model::local::{
        protocol::{Assignment, Report, validate},
        source,
    },
    ui::review::status_label,
};

pub(super) struct Panel {
    path: Entity<InputState>,
    report: Report,
    loading: bool,
    error: Option<String>,
}

pub(super) fn open_button(cx: &Context<AgentReplay>) -> Button {
    Button::new("protocol-open")
        .small()
        .outline()
        .label("Protocole A/B/C")
        .on_click(cx.listener(|view, _, window, cx| {
            let comparison = &mut view.current_browser().comparison;
            comparison.scroll.set_offset(Default::default());
            comparison.protocol = Some(Panel {
                path: cx.new(|cx| InputState::new(window, cx)),
                report: Report::default(),
                loading: false,
                error: None,
            });
            window.focus(&view.detail_focus, cx);
            cx.notify();
        }))
}

impl Panel {
    fn load(view: &mut AgentReplay, cx: &mut Context<AgentReplay>) {
        let browser = view.current_browser();
        let harness = browser.harness;
        let Some(panel) = &mut browser.comparison.protocol else {
            return;
        };
        let input = panel.path.clone();
        let path = local_path(input.read(cx).value().trim());
        panel.loading = true;
        panel.error = None;
        panel.report = Report::default();
        let read = cx.background_spawn(async move { Report::open(&path) });
        cx.spawn(async move |view, cx| {
            let report = read.await;
            let _ = view.update(cx, |view, cx| {
                // Une nouvelle sélection ne doit jamais hériter d’une lecture en cours.
                if let Some(panel) = &mut view.browser(harness).comparison.protocol
                    && panel.path == input
                {
                    panel.loading = false;
                    match report {
                        Ok(report) => panel.report = report,
                        Err(error) => panel.error = Some(error),
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn render(
        &self,
        columns: [Column<'_>; 3],
        view: &AgentReplay,
        cx: &Context<AgentReplay>,
        p: Palette,
    ) -> Div {
        let mut issues = Vec::new();
        let mut runs = columns.map(|col| Run {
            col,
            assignment: self.report.bind(col.harness, col.session, &mut issues),
        });
        runs.sort_by_key(|run| run.assignment.role);
        validate(runs.map(|run| run.assignment), &mut issues);
        let details = runs.map(|run| run.details(view, &mut issues));
        let labels = if runs.map(|r| r.assignment.role) == ["A", "B", "C"] {
            ["A", "B", "C"]
        } else {
            ["Fil 1", "Fil 2", "Fil 3"]
        };
        let mut content = div()
            .px_5()
            .child(
                row()
                    .gap_2()
                    .child(heading("Protocole A/B/C").flex_1())
                    .child(quit_button(cx))
                    .child(picker_button("Modifier…", view, cx)),
            )
            .child(
                row()
                    .mt_2()
                    .gap_2()
                    .child(p.note("Rapport JSONL"))
                    .child(
                        div().min_w_0().flex_1().child(
                            Input::new(&self.path)
                                .id("protocol-path")
                                .small()
                                .aria_label("Rapport local des conditions")
                                .disabled(self.loading),
                        ),
                    )
                    .child(
                        p.button("protocol-load", "Ouvrir", cx, Self::load)
                            .loading(self.loading)
                            .disabled(self.loading),
                    ),
            )
            .when_some(self.error.clone(), |d, error| {
                d.child(p.status("protocol-error", error))
            });
        let status = if issues.is_empty() {
            let mut status = vec![
                "Conditions compatibles · Les écarts ne prouvent pas de causalité.".to_owned(),
            ];
            for (i, pair) in ["B et A", "C et B"].into_iter().enumerate() {
                let (base, other) = (runs[i].col, runs[i + 1].col);
                if !comparable(base, other, 0) {
                    status.push(format!("{pair} · Périmètres différents"));
                } else if !comparable(base, other, 1) {
                    status.push(format!("{pair} · Définitions des tours différentes"));
                }
            }
            status.join("\n")
        } else {
            format!("Écarts suspendus\n{}", issues.join("\n"))
        };
        content = content.child(p.status("protocol-status", status));
        let measures = runs.map(|run| run.col.session.stats.measures());
        for (index, label) in LABELS.into_iter().enumerate() {
            let duration = index == 0;
            let values = labels
                .iter()
                .enumerate()
                .map(|(i, role)| format!("{role} {}", format_metric(measures[i][index], duration)))
                .collect::<Vec<_>>()
                .join("    ");
            let mut deltas = Vec::new();
            for (i, base) in ["B − A", "C − B"].into_iter().enumerate() {
                if issues.is_empty()
                    && comparable(runs[i].col, runs[i + 1].col, index)
                    && let Some(diff) =
                        difference(measures[i][index], measures[i + 1][index], duration)
                {
                    deltas.push(format!("{base}  {diff}"));
                }
            }
            let text = if deltas.is_empty() {
                values
            } else {
                format!("{values}\n{}", deltas.join("    "))
            };
            content = content.child(
                div()
                    .py_2()
                    .border_b_1()
                    .border_color(p.line)
                    .child(heading(label))
                    .child(p.status(label, text)),
            );
        }
        content = content
            .child(p.note("— Indisponible     * Total partiel").mt_2())
            .child(heading("Conditions déclarées et contrôles").mt_5());
        if let Some((book, rule)) = view.review.selected_rule() {
            content = content
                .child(p.note(format!(
                    "{} · Ligne {} · {}",
                    book.source, rule.line, rule.text
                )))
                .when_some(book.warning, |d, warning| d.child(p.note(warning)));
        } else {
            content = content.child(p.note(
                "Pour consulter les contrôles, ouvrez une règle dans Modifications → Règles.",
            ));
        }
        for (i, text) in details.into_iter().enumerate() {
            let col = runs[i].col;
            content = content
                .child(
                    heading(format!(
                        "{} · {} · {}",
                        labels[i],
                        col.origin(),
                        col.scope()
                    ))
                    .mt_3(),
                )
                .child(p.status(labels[i], text));
        }
        content
    }
}

#[derive(Clone, Copy)]
struct Run<'a> {
    col: Column<'a>,
    assignment: Assignment<'a>,
}

impl Run<'_> {
    fn details(self, view: &AgentReplay, issues: &mut Vec<String>) -> String {
        let col = self.col;
        let session = col.session;
        let role = self.assignment.role;
        let parent = session
            .parent_id
            .as_ref()
            .map(|id| format!(" · Parent {id}"))
            .unwrap_or_default();
        let mut lines = vec![
            format!(
                "{} · Fil {}{parent}",
                source(col.harness, session),
                session.id
            ),
            format!("Modèle du journal · {}", models(session)),
        ];
        let Some(data) = self.assignment.data else {
            lines.push("Aucune déclaration unique pour ce fil.".into());
            return lines.join("\n");
        };
        if let Some(model) = &data.model {
            lines.push(format!("Modèle déclaré · {model}"));
        }
        let test = match (data.no_test, data.test.as_deref()) {
            (true, None) => "Aucun",
            (false, None) => "Inconnu",
            (false, Some(id)) => id,
            (true, Some(_)) => "Déclarations contradictoires",
        };
        let snapshot = data.snapshot.as_deref().unwrap_or("Inconnu");
        lines.extend([
            format!(
                "Variante {role} · Tâche {} · Révision initiale {}",
                data.task.as_deref().unwrap_or("—"),
                data.revision.as_deref().unwrap_or("—")
            ),
            format!(
                "Consigne · {}    Test fourni · {test}",
                data.prompt.as_deref().unwrap_or("—")
            ),
            format!(
                "Édition {} · Snapshot {snapshot}",
                data.edit.as_deref().unwrap_or("—")
            ),
        ]);
        if let (Some(edit), Some(snapshot)) = (&data.edit, &data.snapshot) {
            let mut edits = session
                .changes
                .iter()
                .enumerate()
                .filter(|(_, change)| change.call_id() == Some(edit.as_str()));
            if let (Some((index, _)), None) = (edits.next(), edits.next()) {
                if let Some((book, rule)) = view.review.selected_rule() {
                    let review =
                        book.review_snapshot(rule, col.harness, session, index, Some(snapshot));
                    if review.snapshot.is_none() {
                        issues.push(format!("{role} · Snapshot incompatible avec la revue"));
                        lines.push("Contrôles écartés · Snapshot différent".into());
                    } else {
                        if review.ambiguous {
                            lines.push("Preuves ambiguës écartées".into());
                        }
                        if review.checks.is_empty() {
                            lines.push(format!("{snapshot} · Aucun résultat courant"));
                        }
                        for (id, status) in review.checks {
                            lines.push(format!("{snapshot} · {id} · {}", status_label(&status)));
                        }
                        if !review.history.is_empty() {
                            lines.push("Historique".into());
                            for (previous, id, status) in review.history {
                                lines
                                    .push(format!("{previous} · {id} · {}", status_label(&status)));
                            }
                        }
                    }
                } else {
                    lines.push("Aucun résultat courant chargé".into());
                }
            } else {
                issues.push(format!("{role} · Édition absente ou ambiguë"));
                lines.push("Contrôles sans attribution".into());
            }
        } else {
            lines.push("Contrôles sans attribution · Précisez l’édition et le snapshot.".into());
        }
        lines.join("\n")
    }
}
