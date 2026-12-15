mod plot;

use super::{AgentReplay, Browser, Library, Palette, Session, context, row};
use crate::imports::activity::{Event, Instant, Period, Trace, date};
use gpui_kit::{
    Context, Div, KeyDownEvent, Role, ScrollStrategy, TestSupportExt, UniformListScrollHandle,
    Window,
    base::Button,
    component::{Disableable, Sizable, scroll::ScrollableElement},
    div,
    prelude::*,
    rems, uniform_list,
};
use std::{
    ops::Range,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

#[derive(Default)]
pub(super) struct Timeline {
    key: Option<(usize, Option<usize>)>,
    pending: Option<Arc<AtomicBool>>,
    trace: Option<Trace>,
    pub(super) in_diff: bool,
    inventory: bool,
    expanded: bool,
    elapsed: bool,
    level: u8,
    left: f64,
    cursor: usize,
    hover: Option<usize>,
    detail: bool,
    anchor: Option<Instant>,
    reference: Option<Period>,
    scroll: UniformListScrollHandle,
    drag: Option<(f64, f64)>,
}

impl Drop for Timeline {
    fn drop(&mut self) {
        if let Some(cancelled) = &self.pending {
            cancelled.store(true, Ordering::Relaxed);
        }
    }
}

impl Browser {
    pub(in crate::ui) fn open_timeline(&mut self) {
        self.section = 0;
        self.timeline.inventory = false;
        self.timeline.in_diff = false;
        self.timeline.hover = None;
        self.timeline.expanded = false;
        self.timeline.clear();
        self.timeline.level = 0;
        self.timeline.elapsed = false;
        self.timeline.left = 0.;
        self.timeline.select(0);
    }

    pub(in crate::ui) fn dismiss_timeline(&mut self) -> bool {
        if self.timeline.in_diff && !self.reviewing {
            self.return_to_timeline();
            return true;
        }
        let t = &mut self.timeline;
        if self.section != 0 {
            return false;
        }
        if t.inventory {
            t.inventory = false;
        } else if t.detail {
            t.detail = false;
        } else if t.anchor.is_some() || t.reference.is_some() {
            t.clear();
        } else {
            return false;
        }
        true
    }

    pub(super) fn return_to_timeline(&mut self) {
        self.section = 0;
        self.timeline.in_diff = false;
        self.agent = self.timeline.key.and_then(|(_, a)| a);
        if self.agent.is_none() {
            self.change = self.parent_change;
        }
        self.reviewing = false;
        self.timeline.reveal();
    }

    pub(super) fn sync_timeline(&mut self, visible: bool, cx: &mut Context<AgentReplay>) {
        if !visible || self.loading || self.section != 0 {
            return;
        }
        let key = (self.session, self.agent);
        if self.timeline.key == Some(key) {
            return;
        }
        let Some(lib) = &self.library else { return };
        let Some(root) = lib.sessions.get(self.session) else {
            return;
        };
        let session = self.agent.and_then(|i| root.agents.get(i)).unwrap_or(root);
        self.timeline = Timeline::default();
        let request = lib.activity_request(session);
        self.timeline.key = Some(key);
        let token = request.cancelled.clone();
        self.timeline.pending = Some(token.clone());
        let harness = self.harness;
        let read = cx.background_spawn(async move { request.read() });
        cx.spawn(async move |view, cx| {
            let result = read.await;
            let _ = view.update(cx, |view, cx| {
                let timeline = &mut view.browser(harness).timeline;
                if timeline
                    .pending
                    .as_ref()
                    .is_some_and(|current| Arc::ptr_eq(current, &token))
                {
                    timeline.pending = None;
                    timeline.trace = result;
                    timeline.pan(timeline.left);
                    cx.notify();
                }
            });
        })
        .detach();
    }
}

#[derive(Clone, Copy)]
enum Action {
    Inventory,
    Expand,
    Scale,
    All,
    Zoom(i8),
    Pan(i8),
    Step(isize),
    First,
    Last,
    Select(usize),
    Open,
    Start,
    Compare,
    Clear,
}

fn act(view: &mut AgentReplay, action: Action, window: &mut Window, cx: &mut Context<AgentReplay>) {
    let b = view.current_browser();
    let t = &mut b.timeline;
    t.hover = None;
    let len = t.trace.as_ref().map_or(0, |tr| tr.events.len());
    match action {
        Action::Inventory => t.inventory = !t.inventory,
        Action::Expand => t.expanded = !t.expanded,
        Action::Scale => {
            t.elapsed = !t.elapsed;
            t.center();
        }
        Action::All => {
            t.level = 0;
            t.left = 0.;
            t.reveal();
        }
        Action::Zoom(delta) => t.zoom(delta, t.selected_x().unwrap_or(t.left + t.width() / 2.)),
        Action::Pan(delta) => t.pan(t.left + t.width() * f64::from(delta) / 2.),
        Action::Clear => t.clear(),
        _ if len == 0 => return,
        Action::Start => {
            t.anchor = t.selected().and_then(|e| e.at);
            t.detail = false;
        }
        Action::Compare => {
            if let Some(period) = t.period() {
                t.reference = Some(period);
                t.anchor = None;
            }
        }
        Action::Step(n) => t.select(t.cursor.saturating_add_signed(n).min(len - 1)),
        Action::First => t.select(0),
        Action::Last => t.select(len - 1),
        Action::Select(i) => t.select(i),
        Action::Open => {
            if let Some(e) = t.selected()
                && let Some(edit) = e.edit
            {
                if b.agent.is_none() {
                    b.parent_change = b.change;
                }
                b.agent = e.agent.or(b.agent);
                b.change = edit;
                b.reviewing = false;
                b.section = 1;
                t.in_diff = true;
            } else {
                t.detail = !t.detail;
            }
        }
    }
    if b.section == 0 && !t.inventory {
        window.focus(&view.detail_focus, cx);
    }
    view.selection_changed(cx);
}

impl Timeline {
    pub(super) fn matches_sources(
        &self,
        old: Option<&Library>,
        new: &Library,
        root: Option<&Session>,
    ) -> bool {
        let (Some((i, _)), Some(old), Some(after)) = (self.key, old, root) else {
            return false;
        };
        old.sessions
            .get(i)
            .is_some_and(|s| old.same_activity(s, new, after))
    }

    fn width(&self) -> f64 {
        1. / f64::from(1u32 << self.level)
    }

    fn x(&self, tr: &Trace, event: &Event) -> f64 {
        let (pos, total) = if self.elapsed {
            (event.at.unwrap_or(tr.last) - tr.first, tr.elapsed())
        } else {
            (event.axis, tr.events[tr.dated.saturating_sub(1)].axis)
        };
        if total == 0 {
            return 0.;
        }
        pos as f64 / total as f64
    }

    fn visible(&self, tr: &Trace) -> Range<usize> {
        if self.level == 0 {
            return 0..tr.events.len();
        }
        let dated = &tr.events[..tr.dated];
        let start = dated.partition_point(|e| self.x(tr, e) < self.left);
        let end = dated.partition_point(|e| self.x(tr, e) <= self.left + self.width());
        start..end
    }

    fn selected(&self) -> Option<&Event> {
        self.trace.as_ref()?.events.get(self.cursor)
    }

    fn selected_x(&self) -> Option<f64> {
        self.selected()?.at?;
        Some(self.x(self.trace.as_ref()?, self.selected()?))
    }

    fn reveal(&self) {
        if let Some(tr) = &self.trace {
            let range = self.visible(tr);
            if range.contains(&self.cursor) {
                self.scroll
                    .scroll_to_item(self.cursor - range.start, ScrollStrategy::Nearest);
            }
        }
    }

    fn zoom(&mut self, delta: i8, target: f64) {
        self.level = self.level.saturating_add_signed(delta).min(24);
        self.pan(target - self.width() / 2.);
    }

    fn center(&mut self) {
        if let Some(x) = self.selected_x() {
            self.left = (x - self.width() / 2.).clamp(0., 1. - self.width());
        } else {
            self.level = 0;
            self.left = 0.;
        }
        self.reveal();
    }

    fn pan(&mut self, left: f64) {
        self.left = left.clamp(0., 1. - self.width());
        self.hover = None;
        self.detail = false;
        if let Some(tr) = &self.trace {
            let range = self.visible(tr);
            if !range.is_empty() {
                self.cursor = self.cursor.clamp(range.start, range.end - 1);
            }
        }
        self.reveal();
    }

    fn select(&mut self, i: usize) {
        self.cursor = i;
        self.detail = false;
        if self
            .trace
            .as_ref()
            .is_some_and(|tr| !self.visible(tr).contains(&i))
        {
            self.center();
        } else {
            self.reveal();
        }
    }

    fn clear(&mut self) {
        self.anchor = None;
        self.reference = None;
        self.detail = false;
    }

    fn period(&self) -> Option<Period> {
        let a = self.anchor?;
        let b = self.selected()?.at?;
        (a != b).then(|| self.trace.as_ref().unwrap().period(a.min(b)..a.max(b)))
    }

    fn key(&self, key: &str) -> Option<Action> {
        Some(match key {
            "left" | "up" => Action::Step(-1),
            "right" | "down" => Action::Step(1),
            "home" => Action::First,
            "end" => Action::Last,
            "enter" => Action::Open,
            "space" | "s" => Action::Start,
            "c" => Action::Compare,
            "d" => Action::Expand,
            "t" => Action::Scale,
            "+" | "=" => Action::Zoom(1),
            "-" => Action::Zoom(-1),
            "0" => Action::All,
            "pageup" => Action::Pan(-1),
            "pagedown" => Action::Pan(1),
            _ => return None,
        })
    }
}

fn duration(ns: Option<Instant>) -> String {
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
    pub(super) fn render(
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
        let period = self.period();
        let zoom = 1u32 << self.level;
        let status = match trace {
            None if self.pending.is_some() => format!("Lecture de la timeline… · ×{zoom}"),
            None if self.key.is_none() => "Ouverture de la session…".into(),
            None => "Source modifiée ou illisible. Actualisez la bibliothèque.".into(),
            Some(t) if t.events.is_empty() => "Aucun événement disponible dans le journal.".into(),
            Some(t) => format!(
                "Actif {}{} · écoulé {} · ×{zoom}",
                duration(t.active()),
                if t.partial && t.active().is_some() {
                    " (partiel)"
                } else {
                    ""
                },
                duration((t.dated > 1).then(|| t.elapsed()))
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
                    .child(button(
                        "timeline-inventory",
                        "Inventaire",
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
                        if self.expanded { "Réduire" } else { "Pistes" },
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
                            .disabled(self.level == 0),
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
                        .disabled(self.left <= 0.),
                    )
                    .child(
                        button(
                            "timeline-forward",
                            "›",
                            "Déplacer à droite (Page suiv.)",
                            Pan(1),
                        )
                        .disabled(self.left + self.width() >= 1.),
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
            .child(self.plot(tr, p, cx))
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
        if let Some(first) = &self.reference {
            region = region.child(
                div()
                    .truncate()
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
                    .truncate()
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
