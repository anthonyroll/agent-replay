mod audit;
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

use super::{AgentReplay, Palette, check_label, heading, reader, row, sessions::DiffState};
use crate::{
    imports::{InstructionFile, InstructionRequest, Session, Sources, local_path},
    model::{
        Compliance,
        local::{ReportBindings, ResultState, Rule, RuleBook, rules::RuleSet, source},
    },
};

pub(super) struct Panel {
    target: Option<InstructionRequest>,
    revision: u64,
    candidates: Vec<InstructionFile>,
    active: Option<usize>,
    detecting: bool,
    instructions: Entity<InputState>,
    report: Entity<InputState>,
    bindings: ReportBindings,
    others: RuleSet,
    book: Option<RuleBook>,
    selected: usize,
    expanded: bool,
    draft: Option<proposal::Draft>,
    loading: bool,
    error: Option<&'static str>,
}

pub(super) fn status_label(status: &ResultState) -> &'static str {
    match status {
        ResultState::Observed(value) => check_label(*value),
        ResultState::Conflict => "Contradictoire",
        ResultState::Absent => "Absent",
    }
}

impl Panel {
    pub(super) fn select_rule(&mut self, index: usize) -> Option<usize> {
        self.book.as_ref()?.rules.get(index)?;
        Some(std::mem::replace(&mut self.selected, index))
    }

    pub(super) fn searchable(&self) -> Option<&RuleBook> {
        if self.loading || self.draft.is_some() {
            return None;
        }
        self.book.as_ref()
    }

    pub(super) fn selected_rule(&self) -> Option<(&RuleBook, &Rule)> {
        let book = self.book.as_ref()?;
        Some((book, &book.rules[self.selected]))
    }

    pub(super) fn new(window: &mut Window, cx: &mut Context<AgentReplay>) -> Self {
        Self {
            target: None,
            revision: 0,
            candidates: Vec::new(),
            active: None,
            detecting: false,
            instructions: cx.new(|cx| InputState::new(window, cx)),
            report: cx.new(|cx| InputState::new(window, cx)),
            bindings: ReportBindings::default(),
            others: RuleSet::default(),
            book: None,
            selected: 0,
            expanded: false,
            draft: None,
            loading: false,
            error: None,
        }
    }

    pub(super) fn track(&mut self, target: Option<InstructionRequest>) {
        if self.target != target {
            self.target = target;
            self.revision += 1;
            self.candidates.clear();
            self.bindings = ReportBindings::default();
            self.others = RuleSet::default();
            self.active = None;
            self.detecting = false;
            self.loading = false;
            self.book = None;
            self.selected = 0;
            self.expanded = false;
            self.draft = None;
            self.error = None;
        }
    }

    pub(super) fn detect(&mut self, sources: &Sources, cx: &mut Context<AgentReplay>) {
        let Some(request) = self.target.clone() else {
            return;
        };
        if self.detecting || self.loading || self.book.is_some() {
            return;
        }
        self.detecting = true;
        self.error = None;
        let revision = self.revision;
        let sources = sources.clone();
        let read = cx.background_spawn(async move {
            let (files, preferred) = request.discover(&sources);
            let result = preferred.map(|ix| (ix, RuleBook::detected(&files[ix], None)));
            (files, result)
        });
        cx.spawn(async move |view, cx| {
            let (files, result) = read.await;
            let _ = view.update(cx, |view, cx| {
                let panel = &mut view.review;
                if panel.revision != revision {
                    return;
                }
                panel.detecting = false;
                panel.candidates = files;
                if let Some((ix, book)) = result {
                    match book {
                        Ok(book) => {
                            panel.book = Some(book);
                            panel.active = Some(ix);
                            view.search_metadata(cx);
                        }
                        Err(error) => panel.error = Some(error),
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn load(&mut self, choice: Option<usize>, window: &mut Window, cx: &mut Context<AgentReplay>) {
        let mut path = local_path(self.instructions.read(cx).value().trim());
        let active = choice.or_else(|| self.active.filter(|_| path.as_os_str().is_empty()));
        if path.as_os_str().is_empty()
            && let Some(book) = &self.book
        {
            path = book.path.clone();
        }
        let file = active.and_then(|ix| self.candidates.get(ix).cloned());
        let report = self.report.read(cx).value();
        let report =
            (choice.is_none() && !report.trim().is_empty()).then(|| local_path(report.trim()));
        self.loading = true;
        self.detecting = false;
        self.revision += 1;
        let revision = self.revision;
        let panel_id = self.instructions.entity_id();
        self.error = None;
        let read = cx.background_spawn(async move {
            match file {
                Some(file) => RuleBook::detected(&file, report.as_deref()),
                None => RuleBook::open(&path, report.as_deref()),
            }
        });
        cx.spawn_in(window, async move |view, cx| {
            let result = read.await;
            let _ = view.update_in(cx, |view, window, cx| {
                let panel = &mut view.review;
                if panel.instructions.entity_id() != panel_id || panel.revision != revision {
                    return;
                }
                panel.loading = false;
                match result {
                    Ok(book)
                        if book.report_unavailable()
                            && panel
                                .book
                                .as_ref()
                                .is_some_and(|previous| !book.revises(previous)) =>
                    {
                        panel.error = book.warning;
                    }
                    Ok(book) if !panel.bindings.accepts(&book) => {
                        panel.error =
                            Some("Ce rapport est déjà lié à une autre source dans ce fil.");
                    }
                    Ok(book) => {
                        // Le prochain document ne doit pas hériter du rapport précédent.
                        for field in [&panel.instructions, &panel.report] {
                            field.update(cx, |state, cx| state.set_value("", window, cx));
                        }
                        panel.active = active;
                        panel.others.replace(panel.book.take(), &book);
                        panel.book = Some(book);
                        panel.selected = 0;
                        panel.expanded = false;
                        view.search_metadata(cx);
                    }
                    Err(error) => panel.error = Some(error),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn choices(&self, cx: &Context<AgentReplay>, p: Palette) -> Div {
        let heading = row()
            .gap_2()
            .child(p.note("Consignes détectées").flex_1())
            .child(
                p.button("ignore-rules", "Ignorer", cx, |view, _| {
                    let panel = &mut view.review;
                    panel.revision += 1;
                    panel.detecting = false;
                    panel.candidates.clear();
                    panel.others = RuleSet::default();
                    panel.expanded = false;
                    if panel.active.take().is_some() {
                        panel.book = None;
                        panel.selected = 0;
                    }
                    panel.error = None;
                })
                .disabled(self.loading),
            );
        div().flex().flex_col().gap_1().child(heading).children(
            self.candidates.iter().enumerate().map(|(ix, file)| {
                let scope = if file.global { "Globale" } else { "Projet" };
                let selected = self.active == Some(ix);
                let label = format!("{scope} · {}", file.path.display());
                gpui_kit::base::Button::new(format!("instructions-{}", file.path.display()))
                    .accessibility_label(label.clone())
                    .aria_selected(selected)
                    .disabled(self.loading)
                    .rounded_md()
                    .border_1()
                    .border_color(gpui_kit::transparent_black())
                    .when(selected, |b| b.bg(p.selected))
                    .when(!selected, |b| b.hover(|s| s.bg(p.hover)))
                    .focus_visible(|s| s.border_color(p.focus))
                    .active(|s| s.bg(p.selected))
                    .px_2()
                    .py_1()
                    .child(p.note(label).text_color(p.text).min_w_0().flex_1())
                    .on_click(cx.listener(move |view, _, window, cx| {
                        view.review.load(Some(ix), window, cx);
                        cx.notify();
                    }))
            }),
        )
    }

    pub(super) fn summary(&self) -> String {
        if let Some(book) = &self.book {
            let rule = &book.rules[self.selected];
            format!("{}:{} · {}", book.name(), rule.line, rule.text)
        } else {
            "Transmission inconnue · Conformité non évaluée · Aucun contrôle lié au diff".into()
        }
    }

    pub(super) fn render(
        &self,
        view: &AgentReplay,
        session: &Session,
        selected: usize,
        cx: &Context<AgentReplay>,
    ) -> Div {
        let p = Palette::current(cx);
        let browser = view.browsers().0;
        let harness = browser.harness;
        if let (Some(draft), Some(book)) = (&self.draft, &self.book) {
            return draft.render(&book.rules[self.selected], cx, p);
        }
        let mut content = div()
            .px_6()
            .py_2()
            .flex()
            .flex_col()
            .gap_2()
            .when(self.detecting, |d| {
                d.child(p.note("Recherche des consignes…"))
            })
            .when(!self.candidates.is_empty(), |d| {
                d.child(self.choices(cx, p))
            })
            .child(field(
                "rules-path",
                if self.book.is_some() {
                    "Autre fichier"
                } else {
                    "Consignes"
                },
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
                        Button::new("review-load")
                            .small()
                            .outline()
                            .label("Ouvrir")
                            .on_click(cx.listener(|v, _, window, cx| {
                                v.review.load(None, window, cx);
                                cx.notify();
                            }))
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
            let checks = review
                .checks
                .iter()
                .map(|(id, status)| format!("{id} · {}", status_label(status)))
                .collect::<Vec<_>>()
                .join("\n");
            let history = review
                .history
                .iter()
                .map(|check| {
                    format!(
                        "{} · {} · {}",
                        check.snapshot,
                        check.id,
                        status_label(&check.status)
                    )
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
            let assessment = rule.assess(
                match &browser.diff {
                    DiffState::Ready(patch) => Some(&patch.evidence),
                    _ => None,
                },
                review.annotation.is_some() && !review.conflicting_annotations,
            );
            let nav = row()
                .mt_2()
                .gap_2()
                .child(p.button(
                    "audit-toggle",
                    if self.expanded { "Masquer" } else { "Motifs" },
                    cx,
                    |v, _| v.review.expanded = !v.review.expanded,
                ))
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
                .child(p.status("review-document", book.source.clone()))
                .child(p.status("rule-source", format!("{}:{}{}", book.name(), rule.line,
                    if self.active.is_some() { " · Détectée localement" } else { "" })))
                .child(heading(rule.text.clone()))
                .child(p.status("transmission", transmission))
                .child(p.status("applicability", assessment.label))
                .child(p.status("compliance", compliance))
                .when(self.expanded, |d| {
                    let evidence = audit::evidence(book, rule, edit, &review, assessment.reasons);
                    let recurrences = audit::recurrences(view, book, rule, session, selected, &review);
                    d.child(p.status("audit-evidence", evidence))
                        .child(p.status("recurrences", recurrences))
                        .child(heading("Consignes ouvertes dans ce fil"))
                        .child(p.status("rule-comparison", self.others.compare(book, rule)))
                })
                .child(heading(title).mt_2())
                .child(p.status("current-checks", checks))
                .child(heading("Historique").mt_2())
                .when(!self.expanded || review.history.is_empty(), |d| {
                    d.child(p.status("prior-checks", history))
                })
                .when(self.expanded, |d| {
                    d.children(review.history.iter().enumerate().map(|(i, check)| {
                        let index = check.index;
                        let previous = &session.changes[index];
                        let label = format!(
                            "Revoir {} · Événement {} · {} · {} · {}",
                            previous.call_id().unwrap_or_default(),
                            previous.context.position,
                            check.snapshot,
                            check.id,
                            status_label(&check.status)
                        );
                        gpui_kit::base::Button::new(format!("audit-check-{i}"))
                            .accessibility_label(label.clone())
                            .rounded_md()
                            .border_1()
                            .border_color(gpui_kit::transparent_black())
                            .hover(|s| s.bg(p.hover))
                            .focus_visible(|s| s.border_color(p.focus))
                            .active(|s| s.bg(p.selected))
                            .px_2()
                            .py_1()
                            .child(p.note(label).text_color(p.text).min_w_0().flex_1())
                            .on_click(cx.listener(move |view, _, _, cx| {
                                view.current_browser().change = index;
                                view.selection_changed(cx);
                            }))
                    }))
                })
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
