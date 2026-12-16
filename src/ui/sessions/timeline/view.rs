use super::super::context;
use super::{Action, AgentReplay, Event, Nanos, Palette, Period, Session, Timeline, act, row};
use crate::imports::activity::date;
use gpui_kit::{
    Context, Div, KeyDownEvent, Role, TestSupportExt,
    base::Button,
    component::{Disableable, Sizable, scroll::ScrollableElement},
    div,
    prelude::*,
    rems, uniform_list,
};
use std::ops::Range;

pub(in crate::ui::sessions) fn duration(ns: Option<Nanos>) -> String {
    let Some(ns) = ns else {
        return "inconnu".into();
    };
    let s = ns / 1_000_000_000;
    if ns % 1_000_000_000 != 0 {
        return format!("{} s", ns as f64 / 1e9);
    }
    if s < 60 {
        return format!("{s} s");
    }
    if s < 3600 {
        return format!("{} min {:02} s", s / 60, s % 60);
    }
    format!("{} h {:02} min {:02} s", s / 3600, s / 60 % 60, s % 60)
}

fn summary(e: &Event) -> String {
    if e.track == crate::imports::activity::Track::Break {
        return e.label.clone();
    }
    let thread = e
        .agent
        .map_or(String::new(), |i| format!(" · Agent {}", i + 1));
    format!("{} · {}{thread}", e.stamp(), e.label)
}

fn stats(name: &str, period: &Period, partial: bool) -> String {
    let a = date(period.bounds.start);
    let b = date(period.bounds.end);
    let b = if a.get(..10) == b.get(..10) {
        b.get(11..).unwrap_or(&b)
    } else {
        &b
    };
    format!(
        "{name} [{a}, {b}[ · {}{} · {} éd. · {} err. · {} compact.",
        duration(period.active),
        if partial { " (partiel)" } else { "" },
        period.edits,
        period.errors,
        period.compactions
    )
}

impl Timeline {
    pub(in crate::ui::sessions) fn render(
        &self,
        view: &AgentReplay,
        session: &Session,
        key: String,
        cx: &Context<AgentReplay>,
        p: Palette,
    ) -> Div {
        use Action::*;
        let button = |id: &'static str, text: &'static str, tip: &'static str, action: Action| {
            gpui_kit::component::button::Button::new(id)
                .small()
                .outline()
                .label(text)
                .tooltip(tip)
                .on_click(cx.listener(move |view, _, window, cx| act(view, action, window, cx)))
        };
        let mut body = div().flex_1().min_h_0().flex().flex_col().px_3().gap_1();
        if self.inventory {
            return body
                .child(row().child(button(
                    "timeline-show",
                    "← Timeline",
                    "Revenir à la chronologie",
                    Inventory,
                )))
                .child(div().flex_1().min_h_0().child(crate::ui::reader::document(
                    key,
                    "Contexte du fil",
                    context(session, p).pb_6(),
                )));
        }
        let trace = self.trace.as_ref();
        if self.context_back.is_none()
            && let Some(panel) = &self.inspection
        {
            return self.inspector(panel, view, session, key, cx, p);
        }
        let period = self.period();
        let expanded = self.expanded.unwrap_or(view.indicators.detailed);
        if !(self.detail || expanded && self.reference.is_some()) {
            body = body.child(super::super::measures::summary(view, session, cx, p));
        }
        let zoom = 1u32 << self.zoom_level;
        let status = match trace {
            None if self.pending.is_some() => format!("Lecture de la timeline… · ×{zoom}"),
            None if self.key.is_none() => "Ouverture de la session…".into(),
            None => "Source modifiée ou illisible. Actualisez la bibliothèque.".into(),
            Some(t) if t.events.is_empty() => "Aucun événement disponible dans le journal.".into(),
            Some(t) => format!(
                "Actif {}{}{} · ×{zoom}",
                duration(t.active()),
                if t.partial && t.active().is_some() {
                    " (partiel)"
                } else {
                    ""
                },
                if view.indicators.detailed || self.elapsed {
                    format!(" · écoulé {}", duration((t.dated > 1).then(|| t.elapsed())))
                } else {
                    String::new()
                }
            ),
        };
        body = body
            .child(
                row()
                    .gap_2()
                    .flex_shrink_0()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(p.status("timeline-duration", status)),
                    )
                    .child(if self.context_back.is_some() {
                        button(
                            "context-back",
                            "← Répartition",
                            "Revenir au curseur (Échap)",
                            Back,
                        )
                    } else {
                        button(
                            "context-show",
                            "Répartition",
                            "Explorer le contexte (I)",
                            Inspect,
                        )
                        .disabled(trace.is_none_or(|tr| tr.events.is_empty()))
                    })
                    .child(button(
                        "timeline-inventory",
                        "Contexte",
                        "Modèles, outils, skills et MCP",
                        Inventory,
                    )),
            )
            .child(
                row()
                    .gap_1()
                    .flex_shrink_0()
                    .child(button(
                        "timeline-expand",
                        if expanded { "Réduire" } else { "Pistes" },
                        "Afficher ou masquer les pistes détaillées (D)",
                        Expand,
                    ))
                    .child(button(
                        "timeline-scale",
                        if self.elapsed {
                            "Temps actif"
                        } else {
                            "Temps réel"
                        },
                        "Changer d’échelle (T)",
                        Scale,
                    ))
                    .child(
                        button("timeline-minus", "−", "Dézoomer (−)", Zoom(-1))
                            .disabled(self.zoom_level == 0),
                    )
                    .child(button(
                        "timeline-plus",
                        "+",
                        "Zoomer sur la cible (+)",
                        Zoom(1),
                    ))
                    .child(button("timeline-all", "Tout", "Toute la session (0)", All))
                    .child(
                        button(
                            "timeline-rewind",
                            "‹",
                            "Déplacer à gauche (Page préc.)",
                            Pan(-1),
                        )
                        .disabled(self.viewport_start <= 0.),
                    )
                    .child(
                        button(
                            "timeline-forward",
                            "›",
                            "Déplacer à droite (Page suiv.)",
                            Pan(1),
                        )
                        .disabled(self.viewport_start + self.width() >= 1.),
                    ),
            );
        let mut region = div()
            .id("timeline")
            .test_support()
            .role(Role::Region)
            .aria_label("Contexte du fil")
            .track_focus(&view.detail_focus)
            .flex()
            .flex_col()
            .min_h_0()
            .flex_1()
            .border_1()
            .border_color(gpui_kit::transparent_black())
            .focus_visible(move |s| s.border_color(p.focus))
            .on_key_down(cx.listener(|view, event: &KeyDownEvent, window, cx| {
                if event.keystroke.modifiers == Default::default()
                    && let Some(action) = view.current_browser().timeline.key(&event.keystroke.key)
                {
                    cx.stop_propagation();
                    act(view, action, window, cx);
                }
            }));
        let Some(tr) = trace.filter(|t| !t.events.is_empty()) else {
            return body.child(region);
        };
        let visible = self.visible(tr);
        let focus = self.hover.unwrap_or(self.cursor);
        let selected = tr.events.get(focus).filter(|_| visible.contains(&focus));
        let dated = &tr.events[visible.start..visible.end.min(tr.dated)];
        if let (Some(first), Some(last)) = (dated.first(), dated.last()) {
            region = region.child(
                row()
                    .justify_between()
                    .flex_shrink_0()
                    .child(p.note(if self.elapsed { "Réel" } else { "Actif" }))
                    .child(p.note(first.stamp()))
                    .child(p.note(last.stamp())),
            );
        }
        region = region
            .child(self.plot(tr, expanded, p, cx))
            .child(
                row()
                    .gap_1()
                    .py_1()
                    .flex_shrink_0()
                    .child(
                        button("timeline-prev", "←", "Événement précédent (←)", Step(-1))
                            .disabled(self.cursor == 0),
                    )
                    .child(
                        button("timeline-next", "→", "Événement suivant (→)", Step(1))
                            .disabled(self.cursor + 1 == tr.events.len()),
                    )
                    .child(
                        button(
                            "timeline-open",
                            if self.selected().is_some_and(|e| e.edit.is_some()) {
                                "Diff"
                            } else {
                                "Détail"
                            },
                            "Ouvrir la cible (Entrée)",
                            Open,
                        )
                        .disabled(visible.is_empty()),
                    )
                    .child(
                        button(
                            "timeline-start",
                            "Début",
                            "Début inclus, fin exclue (Espace)",
                            Start,
                        )
                        .disabled(self.selected_x().is_none()),
                    )
                    .child(
                        button(
                            "timeline-compare",
                            "Comparer",
                            "Retenir cette période puis en sélectionner une autre (C)",
                            Compare,
                        )
                        .disabled(period.is_none()),
                    )
                    .child(button(
                        "timeline-clear",
                        "Annuler",
                        "Annuler la sélection (Échap)",
                        Clear,
                    )),
            )
            .child(
                div().truncate().flex_shrink_0().child(
                    p.status(
                        "timeline-summary",
                        selected
                            .map(summary)
                            .unwrap_or_else(|| "Aucun événement dans cet intervalle".into()),
                    ),
                ),
            );
        if selected.is_some() {
            region = region.child(
                div()
                    .flex_shrink_0()
                    .truncate()
                    .child(p.status("context-current", super::inspection::current(tr, focus))),
            );
        }
        if let Some(first) = &self.reference {
            region = region.child(
                div()
                    .flex_shrink_0()
                    .child(p.status("timeline-a", stats("A", first, tr.partial))),
            );
        }
        if let Some(period) = &period {
            let name = if self.reference.is_some() {
                "B"
            } else {
                "Période"
            };
            region = region.child(
                div()
                    .flex_shrink_0()
                    .child(p.status("timeline-period", stats(name, period, tr.partial))),
            );
        } else if let Some(start) = self.anchor {
            region = region.child(
                p.note(format!(
                    "Début inclus {} · déplacez la fin exclue avec les flèches",
                    date(start)
                ))
                .truncate(),
            );
        }
        if self.detail
            && let Some(e) = self.selected()
        {
            let span = e
                .span
                .as_ref()
                .map(|s| {
                    format!(
                        " · {} → {} · {}",
                        date(s.start),
                        date(s.end),
                        duration(Some(s.end - s.start))
                    )
                })
                .unwrap_or_default();
            region = region
                .child(p.note(format!(
                    "{} · événement {}{span}",
                    session.source(),
                    e.position
                )))
                .child(p.note(e.label.clone()));
        }
        let start = visible.start;
        let list = uniform_list(
            format!("timeline-{key}"),
            visible.len(),
            cx.processor(move |view, indices: Range<usize>, _, cx| {
                let timeline = &view.browsers().0.timeline;
                indices
                    .filter_map(|row_ix| {
                        let i = start + row_ix;
                        let event = timeline.trace.as_ref()?.events.get(i)?;
                        let label = summary(event);
                        let highlight = timeline.cursor == i;
                        let id = format!(
                            "event-{:?}-{}-{:?}-{i}",
                            event.agent, event.position, event.track
                        );
                        Some(
                            div().h(rems(1.625)).child(
                                Button::new(id)
                                    .role(Role::ListBoxOption)
                                    .accessibility_label(label.clone())
                                    .aria_selected(highlight)
                                    .focusable(false)
                                    .size_full()
                                    .when(highlight, |s| s.bg(p.selected))
                                    .hover(move |s| s.bg(p.hover))
                                    .child(
                                        div()
                                            .px_2()
                                            .text_size(rems(0.8125))
                                            .line_height(rems(1.625))
                                            .truncate()
                                            .child(label),
                                    )
                                    .on_mouse_move(cx.listener(move |view, _, _, cx| {
                                        let t = &mut view.current_browser().timeline;
                                        if t.hover != Some(i) {
                                            t.hover = Some(i);
                                            cx.notify();
                                        }
                                    }))
                                    .on_click(cx.listener(move |view, _, window, cx| {
                                        act(view, Select(i), window, cx);
                                        act(view, Open, window, cx);
                                    })),
                            ),
                        )
                    })
                    .collect()
            }),
        )
        .track_scroll(&self.scroll)
        .size_full();
        body.child(
            region.child(
                div()
                    .id("timeline-events")
                    .test_support()
                    .role(Role::ListBox)
                    .aria_label("Événements visibles")
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .on_hover(cx.listener(|view, inside, _, cx| {
                        if !inside {
                            view.current_browser().timeline.hover = None;
                            cx.notify();
                        }
                    }))
                    .child(list)
                    .vertical_scrollbar(&self.scroll),
            ),
        )
    }
}
