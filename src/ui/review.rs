use gpui_kit::{
    Context, Div, Entity, Window,
    component::{
        Disableable, Sizable,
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
        let field = |id: &'static str, label: &'static str, state: &Entity<InputState>| {
            row().gap_3().child(p.note(label).w(rems(9.))).child(
                div().min_w_0().flex_1().child(
                    Input::new(state)
                        .id(id)
                        .small()
                        .aria_label(label)
                        .disabled(self.loading),
                ),
            )
        };
        let mut content = div()
            .px_6()
            .py_2()
            .flex()
            .flex_col()
            .gap_2()
            .child(field("rules-path", "AGENTS.md", &self.instructions))
            .child(field("report-path", "Rapport facultatif", &self.report))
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
            content = content
                .when_some(book.warning, |d, warning| d.child(p.status("report-warning", warning)))
                .when(review.ambiguous, |d| d.child(p.status("binding-warning", "Attribution ambiguë ou identifiant absent. Les preuves concernées sont écartées.")))
                .child(row().mt_2().gap_2()
                    .child(p.status("rule-source", format!("AGENTS.md:{}", rule.line)))
                    .child(div().flex_1())
                    .child(p.button("rule-prev", "Règle précédente", cx, |v, _| v.review.selected -= 1)
                        .disabled(self.selected == 0))
                    .child(p.button("rule-next", "Règle suivante", cx, |v, _| v.review.selected += 1)
                        .disabled(self.selected + 1 == book.rules.len())))
                .child(p.note(book.source.clone()))
                .child(heading(rule.text.clone()))
                .child(p.status("transmission", transmission))
                .child(p.status("compliance", compliance))
                .child(heading(review.snapshot.map(|id| format!("Contrôles du snapshot {id}")).unwrap_or_else(|| "Contrôles de cette édition".into())).mt_2())
                .child(p.status("current-checks", if checks.is_empty() { "Aucun résultat".into() } else { checks }))
                .child(heading("Historique").mt_2())
                .child(p.status("prior-checks", if history.is_empty() { "Aucun contrôle antérieur".into() } else { history }))
                .child(heading("Proposition").mt_2())
                .child(p.status("proposal", rule.proposal()));
        }
        div().flex_1().min_h_0().child(reader::document(
            "rule-review",
            "Revue de la règle",
            content.pb_6(),
        ))
    }
}
