mod proposal;

use gpui_kit::{
    Context, Div, Entity, Window,
    component::{
        Disableable, Sizable,
        button::Button,
        input::{Input, InputState},
    },
    div,
    prelude::*,
    rems,
};

use super::{AgentReplay, Palette, check_label, heading, reader, row};
use crate::{
    imports::{Harness, Session, local_path},
    model::{
        Compliance,
        local::{ResultState, RuleBook, source},
    },
};

pub(super) struct Panel {
    instructions: Entity<InputState>,
    report: Entity<InputState>,
    book: Option<RuleBook>,
    selected: usize,
    draft: Option<proposal::Draft>,
    loading: bool,
    error: Option<&'static str>,
}

impl Panel {
    pub(super) fn new(window: &mut Window, cx: &mut Context<AgentReplay>) -> Self {
        Self {
            instructions: cx.new(|cx| InputState::new(window, cx)),
            report: cx.new(|cx| InputState::new(window, cx)),
            book: None,
            selected: 0,
            draft: None,
            loading: false,
            error: None,
        }
    }

    fn load(&mut self, cx: &mut Context<AgentReplay>) {
        let path = local_path(self.instructions.read(cx).value().trim());
        let report = self.report.read(cx).value();
        let report = (!report.trim().is_empty()).then(|| local_path(report.trim()));
        self.loading = true;
        self.error = None;
        let read = cx.background_spawn(async move { RuleBook::open(&path, report.as_deref()) });
        cx.spawn(async move |view, cx| {
            let result = read.await;
            let _ = view.update(cx, |view, cx| {
                let panel = &mut view.review;
                panel.loading = false;
                match result {
                    Ok(book) if book.report_unavailable() && panel.book.is_some() => {
                        panel.error = book.warning;
                    }
                    Ok(book) => {
                        panel.book = Some(book);
                        panel.selected = 0;
                    }
                    Err(error) => panel.error = Some(error),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn summary(&self) -> String {
        if let Some(book) = &self.book {
            let rule = &book.rules[self.selected];
            format!("AGENTS.md:{} · {}", rule.line, rule.text)
        } else {
            "Transmission inconnue · Conformité non évaluée · Aucun contrôle lié au diff".into()
        }
    }

    pub(super) fn render(
        &self,
        harness: Harness,
        session: &Session,
        selected: usize,
        cx: &Context<AgentReplay>,
    ) -> Div {
        let p = Palette::current(cx);
        if let (Some(draft), Some(book)) = (&self.draft, &self.book) {
            return draft.render(&book.rules[self.selected], cx, p);
        }
        let mut content = div()
            .px_6()
            .py_2()
            .flex()
            .flex_col()
            .gap_2()
            .child(field(
                "rules-path",
                "AGENTS.md",
                &self.instructions,
                self.loading,
                p,
            ))
            .child(field(
                "report-path",
                "Rapport facultatif",
                &self.report,
                self.loading,
                p,
            ))
            .child(
                row()
                    .gap_3()
                    .child(
                        p.button("review-load", "Ouvrir", cx, |v, cx| v.review.load(cx))
                            .loading(self.loading)
                            .disabled(self.loading),
                    )
                    .child(p.note("Chemins locaux · Lecture seule · En mémoire")),
            )
            .when_some(self.error, |d, error| {
                let message = if self.book.is_some() {
                    format!("{error} Revue précédente conservée.")
                } else {
                    error.to_string()
                };
                d.child(p.status("review-error", message))
            });
        let edit = &session.changes[selected];
        let parent = session
            .parent_id
            .as_ref()
            .map(|id| format!(" · Parent {id}"))
            .unwrap_or_default();
        content = content.child(p.note(format!(
            "{} · Fil {}{parent} · Édition {} · Événement {}",
            source(harness, session),
            session.id,
            edit.call_id().unwrap_or("sans identifiant"),
            edit.context.position
        )));
        if let Some(book) = &self.book {
            let rule = &book.rules[self.selected];
            let review = book.review(rule, harness, session, selected);
            let status_label = |status: &ResultState| match status {
                ResultState::Observed(value) => check_label(*value),
                ResultState::Conflict => "Contradictoire",
                ResultState::Absent => "Absent",
            };
            let checks = review
                .checks
                .iter()
                .map(|(id, status)| format!("{id} · {}", status_label(status)))
                .collect::<Vec<_>>()
                .join("\n");
            let history = review
                .history
                .iter()
                .map(|(snapshot, id, status)| {
                    format!("{snapshot} · {id} · {}", status_label(status))
                })
                .collect::<Vec<_>>()
                .join("\n");
            let transmission = review
                .transmission
                .map(|ix| format!("Règle transmise · Événement {ix}"))
                .unwrap_or_else(|| "Transmission inconnue".into());
            let compliance = match review.annotation {
                _ if review.conflicting_annotations => "Annotations contradictoires".into(),
                Some((Compliance::Compliant, why)) => format!("Conforme · {why}"),
                Some((Compliance::Violation, why)) => format!("Violation · {why}"),
                None => "Conformité non évaluée".into(),
            };
            let nav = row()
                .mt_2()
                .gap_2()
                .child(p.status("rule-source", format!("AGENTS.md:{}", rule.line)))
                .child(div().flex_1())
                .child(
                    Button::new("propose")
                        .small()
                        .outline()
                        .label("Proposer…")
                        .disabled(self.loading)
                        .on_click(cx.listener(|v, _, window, cx| {
                            let panel = &mut v.review;
                            if let Some(book) = &panel.book {
                                panel.draft = Some(proposal::Draft::new(
                                    &book.rules[panel.selected],
                                    window,
                                    cx,
                                ));
                            }
                            cx.notify();
                        })),
                )
                .child(
                    p.button("rule-prev", "Règle précédente", cx, |v, _| {
                        v.review.selected -= 1
                    })
                    .disabled(self.selected == 0),
                )
                .child(
                    p.button("rule-next", "Règle suivante", cx, |v, _| {
                        v.review.selected += 1
                    })
                    .disabled(self.selected + 1 == book.rules.len()),
                );
            let title = review
                .snapshot
                .map(|id| format!("Contrôles du snapshot {id}"))
                .unwrap_or_else(|| "Contrôles de cette édition".into());
            let checks = if checks.is_empty() {
                "Aucun résultat".into()
            } else {
                checks
            };
            let history = if history.is_empty() {
                "Aucun contrôle antérieur".into()
            } else {
                history
            };
            content = content
                .when_some(book.warning, |d, warning| {
                    d.child(p.status("report-warning", warning))
                })
                .when(review.ambiguous, |d| {
                    let warning = "Attribution ambiguë ou identifiant absent. Les preuves concernées sont écartées.";
                    d.child(p.status("binding-warning", warning))
                })
                .child(nav)
                .child(p.note(book.source.clone()))
                .child(heading(rule.text.clone()))
                .child(p.status("transmission", transmission))
                .child(p.status("compliance", compliance))
                .child(heading(title).mt_2())
                .child(p.status("current-checks", checks))
                .child(heading("Historique").mt_2())
                .child(p.status("prior-checks", history))
                .child(heading("Proposition").mt_2())
                .child(p.status("proposal", proposal::description(rule)));
        }
        div().flex_1().min_h_0().child(reader::document(
            "rule-review",
            "Revue de la règle",
            content.pb_6(),
        ))
    }
}

fn field(
    id: &'static str,
    label: &'static str,
    state: &Entity<InputState>,
    disabled: bool,
    p: Palette,
) -> Div {
    row().gap_3().child(p.note(label).w(rems(9.))).child(
        div().min_w_0().flex_1().child(
            Input::new(state)
                .id(id)
                .small()
                .aria_label(label)
                .disabled(disabled),
        ),
    )
}
