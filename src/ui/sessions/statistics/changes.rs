use super::{
    AgentReplay, Comparison, Palette, heading,
    periods::{MEASURES, Periods, Report, Scope},
    protocol, quit_button, row, time,
};
use crate::{
    imports::local_path,
    model::local::changes::{Action, History, Marker},
};
use gpui_kit::{
    Context, Div, Entity, Window,
    component::{
        Disableable, Sizable,
        button::Button,
        input::{Input, InputEvent, InputState},
    },
    div,
    prelude::*,
};
use jiff::{Timestamp, civil::Date};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[derive(Default)]
pub(in crate::ui) struct Changes {
    history: History,
    busy: bool,
    pending_refresh: bool,
    unreadable: bool,
    error: Option<&'static str>,
    selected: Option<usize>,
    scope: Option<Scope>,
    fields: Option<Fields>,
    editing: bool,
    pending: Option<Arc<AtomicBool>>,
    results: Option<Results>,
    individual: Option<usize>,
    other_changes: bool,
}

struct Results {
    summary: String,
    measures: [String; 4],
    report: Report,
}

struct Fields {
    label: Entity<InputState>,
    date: Entity<InputState>,
    config: Entity<InputState>,
    days: [Entity<InputState>; 2],
}

impl Fields {
    fn new(window: &mut Window, cx: &mut Context<AgentReplay>) -> Self {
        let days = std::array::from_fn(|_| {
            let field = cx.new(|cx| InputState::new(window, cx).placeholder("AAAA-MM-JJ"));
            cx.subscribe(&field, |view, _, event, cx| {
                if matches!(event, InputEvent::Change) {
                    view.changes.invalidate();
                    cx.notify();
                }
            })
            .detach();
            field
        });
        Self {
            label: cx.new(|cx| InputState::new(window, cx).placeholder("Changement")),
            date: cx.new(|cx| InputState::new(window, cx).placeholder("AAAA-MM-JJ ou date ISO")),
            config: cx
                .new(|cx| InputState::new(window, cx).placeholder("Chemin absolu du fichier")),
            days,
        }
    }
}

fn stamp(at: i128) -> String {
    Timestamp::from_nanosecond(at)
        .map(|t| t.to_string())
        .unwrap_or_default()
}

fn description(marker: &Marker) -> String {
    let date = marker
        .date
        .map(stamp)
        .unwrap_or_else(|| "Date du changement inconnue".into());
    let mut label = format!("{} · {date}", marker.label);
    if let Some((path, previous, current)) = marker.detected() {
        label.push_str(&format!(
            "\n{} · Relevé le {} · Détecté le {}",
            path.display(),
            stamp(previous),
            stamp(current)
        ));
    }
    label
}

pub(super) fn open_button(cx: &Context<AgentReplay>) -> Button {
    Button::new("before-after")
        .small()
        .outline()
        .label("Avant/après")
        .on_click(cx.listener(|view, _, window, cx| {
            view.open_projects(window, cx);
            view.changes
                .fields
                .get_or_insert_with(|| Fields::new(window, cx));
            if view.changes.scope.is_none() {
                view.changes.scope = Scope::current(view);
            }
            if view.changes.history.markers.is_empty() {
                view.changes.editing = true;
            }
            let state = &mut view.current_browser().comparison;
            state.show_picker(false);
            state.before_after = true;
            window.focus(&view.detail_focus, cx);
            cx.notify();
        }))
}

pub(super) fn free_button(cx: &Context<AgentReplay>) -> Button {
    Button::new("change-free")
        .small()
        .outline()
        .label("Libre")
        .on_click(cx.listener(|view, _, window, cx| {
            let browser = view.current_browser();
            browser.reset_cursor();
            let state = &mut browser.comparison;
            state.before_after = false;
            state.show_protocol = false;
            state.show_picker(state.selected.is_empty());
            if state.choosing {
                window.focus(&view.detail_focus, cx);
            } else {
                window.focus(&view.comparison_focus, cx);
            }
            cx.notify();
        }))
}

impl Changes {
    pub(in crate::ui) fn invalidate(&mut self) {
        if let Some(cancelled) = self.pending.take() {
            cancelled.store(true, Ordering::Relaxed);
        }
        self.results = None;
        self.individual = None;
    }

    fn marker(&self) -> Option<&Marker> {
        self.history.markers.get(self.selected?)
    }

    fn periods(&self, cx: &Context<AgentReplay>) -> Result<Periods, &'static str> {
        let [from, until] = self.fields.as_ref().unwrap().days.each_ref().map(|field| {
            let value = field.read(cx).value();
            match value.trim() {
                "" => Ok(None),
                text => text
                    .parse::<Date>()
                    .map(Some)
                    .map_err(|_| "Dates attendues au format AAAA-MM-JJ."),
            }
        });
        let (from, until) = (from?, until?);
        if from.zip(until).is_some_and(|(a, b)| a > b) {
            return Err("La fin précède le début.");
        }
        let bounds = self
            .marker()
            .and_then(Marker::bounds)
            .ok_or("Choisissez un repère.")?;
        Ok(Periods {
            bounds,
            from,
            until,
        })
    }

    fn step_marker(&mut self, next: bool) {
        let count = self.history.markers.len();
        let current = self.selected.unwrap_or(0);
        self.selected = Some(if next {
            (current + 1) % count
        } else {
            (current + count - 1) % count
        });
        self.editing = false;
        self.invalidate();
    }

    fn edit_button(&self, new: bool, cx: &Context<AgentReplay>) -> Button {
        let (id, label) = if new {
            ("change-new", "Nouveau")
        } else {
            ("change-edit", "Modifier")
        };
        Button::new(id)
            .small()
            .outline()
            .label(label)
            .disabled(self.busy || self.unreadable)
            .on_click(cx.listener(move |view, _, window, cx| {
                let state = &mut view.changes;
                if new {
                    state.selected = None;
                    state.invalidate();
                }
                let marker = state.marker();
                let fields = state.fields.as_ref().unwrap();
                let label = marker.map(|m| m.label.clone()).unwrap_or_default();
                let date = marker.and_then(|m| m.date).map(stamp).unwrap_or_default();
                fields
                    .label
                    .update(cx, |s, cx| s.set_value(label, window, cx));
                fields
                    .date
                    .update(cx, |s, cx| s.set_value(date, window, cx));
                state.editing = true;
                cx.notify();
            }))
    }
}

impl AgentReplay {
    pub(in crate::ui) fn refresh_changes(&mut self, cx: &mut Context<Self>) {
        self.changes.invalidate();
        if self.changes.busy {
            self.changes.pending_refresh = true;
        } else {
            self.update_history(Action::Refresh, cx);
        }
    }

    fn update_history(&mut self, action: Action, cx: &mut Context<Self>) {
        let state = &mut self.changes;
        let refresh = matches!(action, Action::Refresh);
        if state.busy || state.unreadable && !refresh {
            return;
        }
        let annotate = matches!(action, Action::Annotate { .. });
        let path = self
            .preferences
            .as_ref()
            .map(|p| p.with_file_name("changes.json"));
        state.busy = true;
        state.error = None;
        let history = state.history.clone();
        let task = cx.background_spawn(async move { history.update(path.as_deref(), action) });
        cx.spawn(async move |view, cx| {
            let result = task.await;
            let _ = view.update(cx, |view, cx| {
                let state = &mut view.changes;
                state.busy = false;
                if refresh {
                    state.unreadable = result.is_err();
                }
                match result {
                    Ok(history) => {
                        let count = history.markers.len();
                        state.history = history;
                        if annotate
                            || refresh && (!state.editing || state.selected.is_none() && count > 0)
                        {
                            state.selected = state
                                .selected
                                .filter(|i| *i < count)
                                .or(count.checked_sub(1));
                            state.editing = false;
                        }
                        if state.pending_refresh {
                            state.pending_refresh = false;
                            view.refresh_changes(cx);
                        } else if annotate {
                            view.compare_periods(cx);
                        }
                    }
                    Err(error) => state.error = Some(error),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn save_marker(&mut self, cx: &mut Context<Self>) {
        let state = &mut self.changes;
        let fields = state.fields.as_ref().unwrap();
        let text = fields.date.read(cx).value();
        let date = match text.trim() {
            "" => None,
            s => {
                let iso = if s.len() == 10 {
                    format!("{s}T00:00:00Z")
                } else {
                    s.to_owned()
                };
                let Ok(at) = iso.parse::<Timestamp>() else {
                    state.error = Some("Date invalide. Exemple · 2026-12-10T12:00:00Z");
                    return;
                };
                Some(at.as_nanosecond())
            }
        };
        let action = Action::Annotate {
            index: state.selected,
            label: fields.label.read(cx).value().to_string(),
            date,
        };
        self.update_history(action, cx);
    }

    fn step_scope(&mut self, next: bool) {
        let choices = Scope::choices(self);
        let count = choices.len();
        if count == 0 {
            self.changes.scope = None;
        } else {
            let index = choices
                .iter()
                .position(|s| Some(s) == self.changes.scope.as_ref());
            let i = match index {
                None => 0,
                Some(i) if next => (i + 1) % count,
                Some(i) => (i + count - 1) % count,
            };
            self.changes.scope = Some(choices[i].clone());
        }
        self.changes.invalidate();
    }

    fn compare_periods(&mut self, cx: &mut Context<Self>) {
        self.changes.invalidate();
        let Some(scope) = &self.changes.scope else {
            self.changes.error =
                Some("Choisissez un périmètre avec un projet et un modèle connus.");
            return;
        };
        let periods = match self.changes.periods(cx) {
            Ok(periods) => periods,
            Err(error) => {
                self.changes.error = Some(error);
                return;
            }
        };
        let batch = periods.collect(self, scope);
        self.changes.error = None;
        let cancelled = Arc::new(AtomicBool::new(false));
        self.changes.pending = Some(cancelled.clone());
        let token = cancelled.clone();
        let task = cx.background_spawn(async move {
            let report = batch.read(&token);
            Results {
                summary: report.summary(),
                measures: std::array::from_fn(|i| report.measure(i)),
                report,
            }
        });
        cx.spawn(async move |view, cx| {
            let results = task.await;
            let _ = view.update(cx, |view, cx| {
                if !cancelled.load(Ordering::Relaxed) {
                    view.changes.results = Some(results);
                    view.changes.pending = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }
}

fn field(input: &Entity<InputState>, id: &'static str, label: &'static str, p: Palette) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .child(p.note(label))
        .child(Input::new(input).small().id(id).aria_label(label))
}

impl Changes {
    pub(super) fn render(
        &self,
        comparison: &Comparison,
        view: &AgentReplay,
        cx: &Context<AgentReplay>,
        p: Palette,
    ) -> Div {
        let fields = self.fields.as_ref().unwrap();
        let marker = self.marker();
        let count = self.history.markers.len();
        let locked = self.unreadable || self.busy;
        let reading = self.pending.is_some();
        let mut content = div()
            .px_5()
            .child(
                row()
                    .gap_2()
                    .flex_wrap()
                    .child(heading("Avant/après").flex_1())
                    .child(free_button(cx).track_focus(&view.comparison_focus))
                    .when(
                        view.indicators.detailed && comparison.selected.len() == 2,
                        |r| r.child(protocol::open_button(cx)),
                    )
                    .child(quit_button(cx)),
            )
            .when_some(self.error, |d, error| {
                d.child(p.status("change-error", error))
            })
            .when(view.preferences.is_none(), |d| {
                d.child(p.note("Historique limité à cette fenêtre."))
            });
        if count > 0 {
            content = content.child(
                row()
                    .gap_2()
                    .mt_3()
                    .flex_wrap()
                    .child(
                        heading(format!(
                            "Repère · {} sur {count}",
                            self.selected.map_or(0, |i| i + 1)
                        ))
                        .flex_1(),
                    )
                    .when(count > 1 || marker.is_none(), |r| {
                        r.child(
                            p.button("change-prev", "Préc.", cx, |v, _| {
                                v.changes.step_marker(false)
                            })
                            .disabled(self.busy),
                        )
                        .child(
                            p.button("change-next", "Suiv.", cx, |v, _| {
                                v.changes.step_marker(true)
                            })
                            .disabled(self.busy),
                        )
                    })
                    .when(marker.is_some(), |r| r.child(self.edit_button(false, cx)))
                    .child(self.edit_button(true, cx)),
            );
        }
        if let Some(marker) = marker {
            content = content.child(p.status("change-marker", description(marker)));
        }
        if self.editing {
            content = content
                .child(
                    row()
                        .mt_2()
                        .gap_2()
                        .child(field(&fields.label, "change-label", "Libellé", p))
                        .child(field(&fields.date, "change-date", "Date connue (UTC)", p)),
                )
                .child(
                    row()
                        .mt_2()
                        .gap_2()
                        .flex_wrap()
                        .child(
                            p.note("Date seule à minuit UTC ou instant avec fuseau.")
                                .flex_1(),
                        )
                        .child(
                            p.button("change-save", "Enregistrer", cx, AgentReplay::save_marker)
                                .disabled(locked),
                        ),
                );
        }
        if marker.is_some() {
            let scope = self.scope.as_ref().map(Scope::label).unwrap_or_else(|| {
                "Projet ou modèle inconnu. Choisissez un autre périmètre.".into()
            });
            content = content
                .child(
                    row()
                        .mt_3()
                        .gap_2()
                        .flex_wrap()
                        .child(heading("Périmètre").flex_1())
                        .child(p.button("scope-prev", "Précédent", cx, |v, _| v.step_scope(false)))
                        .child(p.button("scope-next", "Suivant", cx, |v, _| v.step_scope(true))),
                )
                .child(p.status("change-scope", scope))
                .child(
                    row()
                        .mt_2()
                        .gap_2()
                        .child(field(&fields.days[0], "change-from", "Début avant", p))
                        .child(field(&fields.days[1], "change-until", "Fin après", p))
                        .child(
                            p.button("change-run", "Comparer", cx, AgentReplay::compare_periods)
                                .loading(reading)
                                .disabled(locked || reading || view.loading()),
                        ),
                )
                .child(p.note(format!(
                    "Jours inclus · {} · Vide pour toute la période.",
                    time::label(&view.time_zone)
                )));
        }
        if let Some(results) = &self.results {
            content = content
                .child(
                    row()
                        .mt_3()
                        .gap_2()
                        .flex_wrap()
                        .child(heading("Médianes par session").flex_1())
                        .child(p.button(
                            "change-values",
                            if self.individual.is_some() {
                                "Masquer les valeurs"
                            } else {
                                "Valeurs individuelles"
                            },
                            cx,
                            |v, _| {
                                v.changes.individual = v.changes.individual.is_none().then_some(0);
                            },
                        )),
                )
                .child(p.note("Une variation ne prouve pas l’effet du réglage."))
                .child(p.status("change-exclusions", results.summary.clone()));
            for ((id, label, _), text) in MEASURES.into_iter().zip(&results.measures) {
                content = content.child(
                    div()
                        .py_2()
                        .border_b_1()
                        .border_color(p.line)
                        .child(heading(label))
                        .child(p.status(id, text.clone())),
                );
            }
            if let Some(page) = self.individual {
                let pages = results.report.pages();
                content =
                    content.child(p.status("change-individual", results.report.individual(page)));
                if pages > 1 {
                    content = content.child(
                        row()
                            .gap_2()
                            .child(p.note(format!("Page {} sur {pages}", page + 1)))
                            .child(
                                p.button("values-prev", "Précédente", cx, move |v, _| {
                                    v.changes.individual = Some(page.saturating_sub(1));
                                })
                                .disabled(page == 0),
                            )
                            .child(
                                p.button("values-next", "Suivante", cx, move |v, _| {
                                    v.changes.individual = Some(page + 1);
                                })
                                .disabled(page + 1 == pages),
                            ),
                    );
                }
            }
        }
        if count > 1 {
            content = content.child(p.button(
                "change-others",
                if self.other_changes {
                    "Masquer les autres changements"
                } else {
                    "Autres changements connus"
                },
                cx,
                |v, _| {
                    v.changes.other_changes = !v.changes.other_changes;
                },
            ));
            if self.other_changes {
                for (i, marker) in self.history.markers.iter().enumerate() {
                    if Some(i) != self.selected {
                        content = content.child(p.note(description(marker)).mt_1());
                    }
                }
            }
        }
        content.child(self.configurations(fields, locked, cx, p))
    }

    fn configurations(
        &self,
        fields: &Fields,
        locked: bool,
        cx: &Context<AgentReplay>,
        p: Palette,
    ) -> Div {
        let input = fields.config.clone();
        let watch = p.button("change-watch", "Suivre", cx, move |v, cx| {
            let path = local_path(input.read(cx).value().trim());
            v.update_history(Action::Watch(path), cx);
        });
        let mut content =
            div()
                .mt_4()
                .child(heading("Configurations suivies"))
                .child(p.note(
                    "À l’ouverture et à l’actualisation, seuls les fichiers choisis sont relus.",
                ))
                .child(p.note(
                    "L’historique conserve une empreinte et les dates de relevé, sans le contenu.",
                ))
                .child(
                    row()
                        .gap_2()
                        .mt_2()
                        .child(
                            div().flex_1().min_w_0().child(
                                Input::new(&fields.config)
                                    .id("change-config")
                                    .small()
                                    .aria_label("Configuration à suivre"),
                            ),
                        )
                        .child(watch.disabled(locked)),
                );
        if self.history.unavailable > 0 {
            content = content.child(p.note(format!(
                "Relevés indisponibles · {}",
                self.history.unavailable
            )));
        }
        for path in self.history.paths() {
            let path = path.clone();
            content = content.child(
                row()
                    .gap_2()
                    .mt_2()
                    .child(p.note(path.display().to_string()).flex_1().min_w_0())
                    .child(
                        Button::new(format!("stop-{}", path.display()))
                            .small()
                            .outline()
                            .label("Ne plus suivre")
                            .disabled(locked)
                            .on_click(cx.listener(move |view, _, _, cx| {
                                view.update_history(Action::Stop(path.clone()), cx);
                                cx.notify();
                            })),
                    ),
            );
        }
        content
    }
}
