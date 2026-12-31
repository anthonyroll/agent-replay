mod history;
mod hooks;
mod inspection;
mod plot;
mod view;
pub(super) use view::duration;

use super::{AgentReplay, Browser, Library, Palette, Session, row};
use crate::imports::activity::{Event, Nanos, Period, Trace};
use gpui_kit::{Context, Window, prelude::*};
use std::{
    ops::Range,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

#[derive(Default)]
pub(super) struct Timeline {
    hooks: hooks::Panel,
    exported: bool,
    key: Option<(usize, Option<usize>)>,
    pub(super) sought: Option<super::search::Location>,
    pending: Option<Arc<AtomicBool>>,
    trace: Option<Trace>,
    pub(super) in_diff: bool,
    inventory: bool,
    inspection: Option<inspection::Inspection>,
    context_back: Option<usize>,
    pub(super) expanded: Option<bool>,
    elapsed: bool,
    // Fenêtre normalisée sur l’axe choisi. Chaque cran divise la largeur par deux.
    zoom_level: u8,
    viewport_start: f64,
    cursor: usize,
    hover: Option<usize>,
    detail: bool,
    anchor: Option<Nanos>,
    period_end: Option<Nanos>,
    history_focus: Option<gpui_kit::FocusHandle>,
    reference: Option<Period>,
    history: history::History,
    drag: Option<(f64, f64)>,
}

impl Drop for Timeline {
    fn drop(&mut self) {
        if let Some(cancelled) = &self.pending {
            cancelled.store(true, Ordering::Relaxed);
        }
    }
}

impl AgentReplay {
    pub(in crate::ui) fn focus_timeline(&self, window: &mut Window, cx: &mut Context<Self>) {
        let handle = self
            .browsers()
            .0
            .timeline
            .history_focus
            .as_ref()
            .unwrap_or(&self.detail_focus);
        window.focus(handle, cx);
    }
}

impl Browser {
    pub(in crate::ui) fn open_timeline(&mut self) {
        self.section = 0;
        self.timeline.inventory = false;
        self.timeline.hooks.open = false;
        self.timeline.inspection = None;
        self.timeline.context_back = None;
        self.timeline.in_diff = false;
        self.timeline.hover = None;
        self.timeline.expanded = None;
        self.timeline.clear();
        self.timeline.zoom_level = 0;
        self.timeline.elapsed = false;
        self.timeline.viewport_start = 0.;
        self.timeline.select(0);
    }

    pub(in crate::ui) fn dismiss_timeline(&mut self) -> bool {
        if self.timeline.in_diff {
            self.return_to_timeline();
            return true;
        }
        let t = &mut self.timeline;
        if self.section != 0 {
            return false;
        }
        if t.hooks.open {
            t.hooks.open = false;
        } else if t.inventory {
            t.inventory = false;
        } else if t.context_back.is_some() {
            t.restore_context();
        } else if t.inspection.is_some() {
            t.inspection = None;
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
    }

    pub(super) fn sync_timeline(&mut self, visible: bool, cx: &mut Context<AgentReplay>) {
        if !visible
            || self.loading
            || !matches!(self.section, 0 | 2 | 3)
            || self.timeline.inventory && self.section == 0
        {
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
        let target = self
            .tree
            .parent
            .as_ref()
            .and_then(|t| t.selected())
            .map(|e| {
                (
                    e.at,
                    (e.agent == self.agent).then_some((e.position, e.track)),
                )
            });
        let sought = self.timeline.sought;
        self.timeline = Timeline::default();
        self.timeline.sought = sought;
        self.timeline.exported = self
            .timeline
            .sought
            .is_some_and(|location| location.exported());
        let request = if self.timeline.exported {
            lib.extension_request(session, &root.id)
        } else if self.agent.is_some() {
            lib.thread_activity_request(session, &root.id)
        } else {
            lib.activity_request(root)
        };
        self.timeline.key = Some(key);
        let token = request.cancelled.clone();
        self.timeline.pending = Some(token.clone());
        let harness = self.harness;
        let read = cx.background_spawn(async move { request.read() });
        cx.spawn(async move |view, cx| {
            let result = read.await;
            let _ = view.update(cx, |view, cx| {
                let detailed = view.indicators.detailed;
                let timeline = &mut view.browser(harness).timeline;
                if timeline
                    .pending
                    .as_ref()
                    .is_some_and(|current| Arc::ptr_eq(current, &token))
                {
                    timeline.pending = None;
                    timeline.trace = result;
                    timeline.history.detailed = detailed;
                    if let Some(location) = timeline.sought.take()
                        && let Some(trace) = &timeline.trace
                    {
                        if let Some(i) = trace.events.iter().position(|e| location.matches(e)) {
                            timeline.cursor = i;
                            // Un chargement ou un résultat ordinaire peut être absent
                            // des échanges synthétiques. Révéler alors la ligne technique.
                            timeline.history.journal =
                                !trace.exchanges.groups.iter().any(|g| g.items.contains(&i));
                            timeline.fold_history(history::Fold::Message(i), true);
                            timeline.reveal();
                        } else {
                            timeline.trace = None;
                        }
                        cx.notify();
                        return;
                    }
                    if let Some((at, identity)) = target
                        && let Some(trace) = &timeline.trace
                    {
                        // Un même instant peut contenir un appel et son édition.
                        // Conserver l’événement exact quand il appartient au fil ouvert.
                        let start = trace.events[..trace.dated].partition_point(|e| e.at < at);
                        let candidates = if at.is_some() { start } else { trace.dated };
                        timeline.cursor = trace.events[candidates..]
                            .iter()
                            .take_while(|e| e.at == at)
                            .position(|e| identity == Some((e.position, e.track)))
                            .map_or_else(
                                || start.min(trace.dated.saturating_sub(1)),
                                |i| candidates + i,
                            );
                    }
                    timeline.pan(timeline.viewport_start);
                    if target.is_some() {
                        timeline.reveal();
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }
}

#[derive(Clone, Copy)]
enum Action {
    Hooks,
    Inspect,
    Initial,
    Category(usize),
    Source(usize),
    Page(usize),
    Back,
    Rules(usize),
    Inventory,
    Journal,
    Compaction,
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
    let detailed = view.indicators.detailed;
    let b = view.current_browser();
    let t = &mut b.timeline;
    t.hover = None;
    let len = t.trace.as_ref().map_or(0, |tr| tr.events.len());
    match action {
        Action::Hooks => {
            hooks::show(view, cx);
            return;
        }
        Action::Inventory => t.inventory = !t.inventory,
        Action::Journal => t.toggle_journal(),
        Action::Compaction => {
            if let Some(tr) = &t.trace {
                let markers = &tr.tracks[crate::imports::activity::Track::Compaction as usize];
                if let Some(&next) = markers
                    .get(markers.partition_point(|&i| i <= t.cursor))
                    .or_else(|| markers.first())
                {
                    t.select(next);
                }
            }
        }
        Action::Expand => t.expanded = Some(!t.expanded.unwrap_or(detailed)),
        Action::Scale => {
            t.elapsed = !t.elapsed;
            t.center();
        }
        Action::All => {
            t.zoom_level = 0;
            t.viewport_start = 0.;
            t.reveal();
        }
        Action::Zoom(delta) => t.zoom(
            delta,
            t.selected_x().unwrap_or(t.viewport_start + t.width() / 2.),
        ),
        Action::Pan(delta) => t.pan(t.viewport_start + t.width() * f64::from(delta) / 2.),
        Action::Clear => t.clear(),
        _ if len == 0 => return,
        Action::Inspect if t.context_back.is_some() => t.restore_context(),
        Action::Inspect if t.inspection.is_some() => t.inspection = None,
        Action::Inspect => t.inspect(),
        Action::Back => t.restore_context(),
        Action::Category(index) => {
            if let Some(panel) = &mut t.inspection {
                panel.open = (panel.open != Some(index)).then_some(index);
                panel.offset = 0;
            }
        }
        Action::Page(offset) => {
            if let Some(panel) = &mut t.inspection {
                panel.offset = offset;
            }
        }
        Action::Source(index) => {
            t.context_back = Some(t.cursor);
            t.select(index);
            t.detail = true;
        }
        Action::Initial => {
            if let Some(i) = t
                .trace
                .as_ref()
                .and_then(|tr| tr.history(tr.events[t.cursor].agent))
                .and_then(|h| h.initial)
            {
                t.select(i);
            }
        }
        Action::Start => {
            t.anchor = t.selected().and_then(|e| e.at);
            t.period_end = None;
            t.refresh_history(false);
            t.detail = false;
        }
        Action::Compare => {
            if let Some(period) = t.period() {
                t.reference = Some(period);
                t.anchor = None;
                t.refresh_history(false);
            }
        }
        Action::Step(n) => t.select(t.cursor.saturating_add_signed(n).min(len - 1)),
        Action::First => t.select(0),
        Action::Last => t.select(len - 1),
        Action::Select(i) => t.select(i),
        Action::Open | Action::Rules(_) => {
            let event = match action {
                Action::Rules(i) => t.trace.as_ref().and_then(|tr| tr.events.get(i)),
                _ => t.selected(),
            };
            if let Some(e) = event
                && let Some(edit) = e.edit
            {
                if b.agent.is_none() {
                    b.parent_change = b.change;
                }
                b.agent = e.agent.or(b.agent);
                b.change = edit;
                b.reviewing = matches!(action, Action::Rules(_));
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
    pub(super) fn resume(&mut self) {
        if self.pending.is_some() {
            self.key = None;
        }
    }

    pub(super) fn show_inventory(&mut self) {
        self.inventory = true;
    }

    pub(super) fn set_detailed(&mut self, detailed: bool) {
        self.expanded = None;
        self.history.detailed = detailed;
        if !detailed {
            self.history.journal = false;
        }
        self.refresh_history(self.history.revealed.is_some());
    }

    pub(super) fn showing_charts(&self) -> bool {
        !self.inventory && (self.inspection.is_none() || self.context_back.is_some())
    }

    pub(super) fn selected_agent(&self) -> Option<usize> {
        self.selected()?.agent
    }

    pub(super) fn trace(&self) -> Option<&Trace> {
        self.trace.as_ref()
    }

    pub(super) fn lane_status(&self) -> &'static str {
        if self.pending.is_some() || self.key.is_none() {
            "Lecture des intervalles…"
        } else {
            "Source modifiée ou illisible. Actualisez la bibliothèque."
        }
    }

    fn lane_position(&self, tr: &Trace, at: Nanos) -> f32 {
        let index = tr.events[..tr.dated].partition_point(|e| e.at < Some(at));
        let x = tr.events.get(index).map_or(1., |e| self.x(tr, e));
        ((x - self.viewport_start) / self.width()) as f32
    }

    pub(super) fn lane_segments(&self, spans: &[Range<Nanos>]) -> Vec<(f32, f32)> {
        let Some(tr) = &self.trace else {
            return Vec::new();
        };
        let x = |at| self.lane_position(tr, at);
        let mut segments = Vec::new();
        let mut i = spans.partition_point(|s| x(s.end) < 0.);
        // Même résolution que les repères de la timeline. Ne pas dessiner
        // des milliers d’intervalles superposés dans une colonne.
        while let Some(span) = spans.get(i) {
            let left = x(span.start).max(0.);
            if left > 1. {
                break;
            }
            i += spans[i..]
                .partition_point(|s| x(s.start) < left + 1. / 160.)
                .max(1);
            segments.push((left, x(spans[i - 1].end).min(1.)));
        }
        segments
    }

    pub(super) fn lane_cursor(&self) -> Option<f32> {
        self.selected_x()
            .map(|x| ((x - self.viewport_start) / self.width()) as f32)
    }

    pub(super) fn axis_label(&self) -> String {
        let scale = if self.elapsed {
            "Temps réel"
        } else {
            "Temps actif"
        };
        format!("{scale} · ×{}", 1u32 << self.zoom_level)
    }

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
        1. / f64::from(1u32 << self.zoom_level)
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
        if self.zoom_level == 0 {
            return 0..tr.events.len();
        }
        let dated = &tr.events[..tr.dated];
        let start = dated.partition_point(|e| self.x(tr, e) < self.viewport_start);
        let end = dated.partition_point(|e| self.x(tr, e) <= self.viewport_start + self.width());
        start..end
    }

    fn selected(&self) -> Option<&Event> {
        self.trace.as_ref()?.events.get(self.cursor)
    }

    fn selected_x(&self) -> Option<f64> {
        let event = self.selected()?;
        event.at?;
        Some(self.x(self.trace.as_ref()?, event))
    }

    fn zoom(&mut self, delta: i8, target: f64) {
        self.zoom_level = self.zoom_level.saturating_add_signed(delta).min(24);
        self.pan(target - self.width() / 2.);
    }

    fn center(&mut self) {
        if let Some(x) = self.selected_x() {
            self.viewport_start = (x - self.width() / 2.).clamp(0., 1. - self.width());
        } else {
            self.zoom_level = 0;
            self.viewport_start = 0.;
        }
        self.reveal();
    }

    fn pan(&mut self, left: f64) {
        self.viewport_start = left.clamp(0., 1. - self.width());
        self.hover = None;
        self.detail = false;
        if let Some(tr) = &self.trace {
            let range = self.visible(tr);
            if !range.is_empty() {
                self.cursor = self.cursor.clamp(range.start, range.end - 1);
            }
        }
        if self.history.revealed.is_some() {
            self.reveal();
        } else {
            self.refresh_history(false);
        }
    }

    fn select(&mut self, i: usize) {
        self.period_end = None;
        self.history_focus = None;
        self.cursor = i;
        if self.trace.is_none() {
            return;
        }
        if self.inspection.is_some() && self.context_back.is_none() {
            self.inspect();
        }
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
        self.period_end = None;
        self.anchor = None;
        self.reference = None;
        self.detail = false;
        self.refresh_history(false);
    }

    fn period(&self) -> Option<Period> {
        let trace = self.trace.as_ref()?;
        let a = self.anchor?;
        let b = self.period_end.or(self.selected()?.at)?;
        (a != b).then(|| trace.period(a.min(b)..a.max(b)))
    }

    fn key(&self, key: &str) -> Option<Action> {
        Some(match key {
            "j" => Action::Journal,
            "m" => Action::Compaction,
            "left" | "up" => Action::Step(-1),
            "right" | "down" => Action::Step(1),
            "home" => Action::First,
            "end" => Action::Last,
            "enter" => Action::Open,
            "space" | "s" => Action::Start,
            "c" => Action::Compare,
            "d" => Action::Expand,
            "i" => Action::Inspect,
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
