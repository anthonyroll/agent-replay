use super::super::context;
use super::{Action, AgentReplay, Nanos, Palette, Period, Session, Timeline, act, row};
use crate::ui::time;
use gpui_kit::{
    Context, Div, KeyDownEvent, Role, TestSupportExt,
    component::{Disableable, Sizable},
    div,
    prelude::*,
};
use jiff::tz::TimeZone;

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

fn stats(name: &str, period: &Period, partial: bool, zone: &TimeZone) -> String {
    let a = time::precise(period.bounds.start, zone);
    let b = time::precise(period.bounds.end, zone);
    let a_offset = a.rsplit_once(' ');
    let b_offset = b.rsplit_once(' ');
    let (a, b) = match (a_offset, b_offset) {
        (Some((a, offset)), Some((end, other)))
            if offset == other && a.get(..10) == end.get(..10) =>
        {
            (a, b.get(11..).unwrap_or(&b))
        }
        _ => (a.as_str(), b.as_str()),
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
        window: &gpui_kit::Window,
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
        if self.hooks.open {
            return self.hooks.render(self, view, cx, p);
        }
        if self.inventory {
            return body
                .child(row().child(button(
                    "timeline-show",
                    "← Timeline",
                    "Revenir à la chronologie",
                    Inventory,
                )))
                .child(
                    div().flex_1().min_h_0().child(crate::ui::reader::document(
                        key,
                        "Contexte du fil",
                        div()
                            .when_some(view.inventory_match(session), |body, label| {
                                body.child(
                                    div()
                                        .mx_6()
                                        .my_2()
                                        .px_3()
                                        .py_2()
                                        .rounded_md()
                                        .bg(p.selected)
                                        .child(p.status("inventory-match", label)),
                                )
                            })
                            .child(context(session, p).pb_6()),
                    )),
                );
        }
        let zone = &view.time_zone;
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
                "Actif {}{}{} · ×{zoom}{}",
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
                },
                if t.exchanges.partial || t.partial {
                    " · Historique partiel"
                } else {
                    ""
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
                    .when(
                        trace.is_some_and(|t| {
                            !t.tracks[crate::imports::activity::Track::Compaction as usize]
                                .is_empty()
                        }),
                        |bar| {
                            bar.child(button(
                                "timeline-compaction",
                                "◇ Compactage",
                                "Rejoindre le compactage suivant (M)",
                                Compaction,
                            ))
                        },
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
                    .child(
                        button(
                            "timeline-hooks",
                            "Repères",
                            "Corrections, annotations et hooks facultatifs",
                            Hooks,
                        )
                        .disabled(trace.is_none()),
                    )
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
                    .when(
                        trace.is_some_and(|t| !t.events.is_empty())
                            && (view.indicators.detailed
                                || self.history.journal
                                || self.history.empty()),
                        |bar| {
                            bar.child(button(
                                "history-journal",
                                if self.history.journal {
                                    "Voir les échanges"
                                } else {
                                    "Voir le journal technique"
                                },
                                "Basculer entre historique et événements techniques (J)",
                                Journal,
                            ))
                        },
                    )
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
                    && (view.detail_focus.is_focused(window)
                        || !matches!(event.keystroke.key.as_str(), "enter" | "space"))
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
        let preview = self.hover.or(self.history.keyboard_preview(window));
        let focus = preview.unwrap_or(self.cursor);
        let selected = tr.events.get(focus).filter(|_| visible.contains(&focus));
        let precise =
            view.indicators.detailed || self.history.journal || self.context_back.is_some();
        let summary = if precise {
            selected
                .map(|e| super::history::summary(e, zone, true))
                .unwrap_or_else(|| "Aucun événement dans cet intervalle".into())
        } else {
            let start = session
                .started_at
                .parse::<jiff::Timestamp>()
                .ok()
                .map(|stamp| stamp.as_nanosecond())
                .or(tr.events[0].at);
            let date = time::session_date(start, jiff::Timestamp::now().as_nanosecond(), zone);
            match selected {
                Some(e) if self.detail && preview.is_none() => {
                    format!(
                        "{date} · {} · {}",
                        session.source(),
                        super::history::summary(e, zone, false)
                    )
                }
                Some(e) if preview.is_some() || self.history.revealed.is_some() => {
                    format!("{date} · {}", super::history::summary(e, zone, false))
                }
                None => format!("{date} · Aucun événement dans cet intervalle"),
                _ => date,
            }
        };
        let dated = &tr.events[visible.start..visible.end.min(tr.dated)];
        if let (Some(first), Some(last)) = (dated.first(), dated.last()) {
            region = region.child(
                row()
                    .justify_between()
                    .flex_shrink_0()
                    .child(p.note(if self.elapsed { "Réel" } else { "Actif" }))
                    .child(p.note(time::label(zone)).truncate())
                    .child(p.note(time::clock(first.at.unwrap(), zone)))
                    .child(p.note({
                        let end = last.at.unwrap();
                        let hour = time::clock(end, zone);
                        if time::day(first.at.unwrap(), zone) != time::day(end, zone) {
                            format!("{} · {hour}", time::day(end, zone))
                        } else {
                            hour
                        }
                    })),
            );
        }
        region = region
            .child(self.plot(tr, expanded, p, cx, preview))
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
                div()
                    .truncate()
                    .flex_shrink_0()
                    .child(p.status("timeline-summary", summary)),
            );
        if selected.is_some() && (precise || expanded) {
            region = region.child(div().flex_shrink_0().truncate().child(p.status(
                "context-current",
                super::inspection::current(tr, focus, zone, precise),
            )));
        }
        if let Some(first) = &self.reference {
            region = region.child(
                div()
                    .flex_shrink_0()
                    .truncate()
                    .child(p.status("timeline-a", stats("A", first, tr.partial, zone))),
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
                    .truncate()
                    .child(p.status("timeline-period", stats(name, period, tr.partial, zone))),
            );
        } else if let Some(start) = self.anchor {
            region = region.child(
                p.note(format!(
                    "Début inclus {} · déplacez la fin exclue avec les flèches",
                    time::precise(start, zone)
                ))
                .truncate(),
            );
        }
        if self.detail
            && precise
            && let Some(e) = self.selected()
        {
            let span = e
                .span
                .as_ref()
                .map(|s| {
                    format!(
                        " · {} → {} · {}",
                        time::precise(s.start, zone),
                        time::precise(s.end, zone),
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
                .child(p.note(super::history::description(e, zone)).truncate());
        }
        body.child(region.child(self.history.render(key, p, cx)))
    }
}
