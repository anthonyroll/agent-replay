use super::{
    AgentReplay, Browser, Harness, Palette, Session, edits, row, short_id, statistics, time,
};
use gpui_kit::{
    Context, Div, FocusHandle, FontWeight, KeyDownEvent, Role, ScrollStrategy, TestSupportExt,
    UniformListScrollHandle, Window, base::Button, component::scroll::ScrollableElement, div,
    prelude::*, rems, uniform_list,
};
use std::ops::Range;

fn source(session: &Session) -> &'static str {
    if session.origin == crate::imports::Origin::Agent {
        "Sous-agent orphelin"
    } else {
        session.source()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Threads {
    Sessions,
    Agents,
    Candidates,
}

pub(super) fn identity(harness: Harness, session: &Session) -> String {
    format!(
        "{harness:?}:{:?}:{:?}:{:?}",
        session.origin, session.parent_id, session.id
    )
}

impl Threads {
    fn id(self) -> &'static str {
        match self {
            Self::Sessions => "session-list",
            Self::Agents => "agent-list",
            Self::Candidates => "comparison-list",
        }
    }

    fn focus(self, view: &AgentReplay) -> &FocusHandle {
        match self {
            Self::Sessions => &view.list_focus,
            _ => &view.detail_focus,
        }
    }

    fn scroll(self, browser: &Browser) -> &UniformListScrollHandle {
        match self {
            Self::Sessions => &browser.scroll,
            _ => &browser.detail_scroll,
        }
    }

    fn cursor(self, browser: &Browser) -> usize {
        match self {
            Self::Sessions => browser.session,
            _ => browser.cursor,
        }
    }

    fn activate(
        self,
        ix: usize,
        view: &mut AgentReplay,
        window: &mut Window,
        cx: &mut Context<AgentReplay>,
    ) {
        window.focus(self.focus(view), cx);
        match self {
            Self::Sessions => {
                let browser = view.current_browser();
                let changed = browser.session != ix || browser.agent.is_some();
                browser.select(ix, false);
                if changed {
                    browser.open_timeline();
                    window.focus(&view.detail_focus, cx);
                }
            }
            Self::Agents => {
                let b = view.current_browser();
                b.open_thread(ix);
                if b.agent.is_some() {
                    window.focus(&view.back_focus, cx);
                }
            }
            Self::Candidates => {
                let (browser, others) = view.browsers();
                let Some(key) = statistics::candidate(browser, others, ix).map(|col| col.key())
                else {
                    return;
                };
                let b = view.current_browser();
                b.cursor = ix;
                b.comparison.toggle(key);
            }
        }
        view.selection_changed(cx);
    }

    fn key(
        self,
        count: usize,
        view: &mut AgentReplay,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<AgentReplay>,
    ) {
        if count == 0 || event.keystroke.modifiers != Default::default() {
            return;
        }
        let browser = view.current_browser();
        if self == Self::Agents && browser.tree.key(browser.cursor, &event.keystroke.key) {
            cx.stop_propagation();
            cx.notify();
            return;
        }
        let scroll = self.scroll(browser);
        let ix = self.cursor(browser).min(count - 1);
        let page = || {
            let state = scroll.0.borrow();
            state
                .last_item_size
                .map(|size| (state.base_handle.bounds().size.height / size.item.height) as usize)
                .unwrap_or(1)
                .max(1)
        };
        let next = match event.keystroke.key.as_str() {
            "up" => ix.saturating_sub(1),
            "down" => (ix + 1).min(count - 1),
            "home" => 0,
            "end" => count - 1,
            "pageup" => ix.saturating_sub(page()),
            "pagedown" => ix.saturating_add(page()).min(count - 1),
            "enter" | "space" => {
                cx.stop_propagation();
                if !event.is_held {
                    self.activate(ix, view, window, cx);
                }
                return;
            }
            _ => return,
        };
        cx.stop_propagation();
        scroll.scroll_to_item(next, ScrollStrategy::Nearest);
        if self == Self::Sessions {
            if ix != next {
                browser.select(next, false);
            }
            view.selection_changed(cx);
        } else {
            browser.cursor = next;
            cx.notify();
        }
    }

    pub(super) fn render(self, view: &AgentReplay, count: usize, cx: &Context<AgentReplay>) -> Div {
        let (browser, _) = view.browsers();
        let p = Palette::current(cx);
        let scroll = self.scroll(browser);
        let label = match self {
            Self::Sessions => "Sessions",
            Self::Agents => "Sous-agents",
            Self::Candidates => "Sessions à comparer",
        };
        let list = uniform_list(
            format!("rows-{:?}-{}", browser.harness, self.id()),
            count,
            cx.processor(move |view, range: Range<usize>, window, cx| {
                let (browser, others) = view.browsers();
                let cursor = self.cursor(browser).min(count.saturating_sub(1));
                let focused = self.focus(view).is_focused(window);
                range
                    .filter_map(|ix| {
                        let library = browser.library.as_ref()?;
                        let (harness, session, name, content, selected) = match self {
                            Self::Sessions => {
                                let s = library.sessions.get(ix)?;
                                let (date, time) = time::activity(s.activity_at(), &view.time_zone);
                                let name = format!(
                                    "{}, {date} {time} {}, {}, {}",
                                    source(s),
                                    time::label(&view.time_zone),
                                    edits(s.changes.len()),
                                    s.id
                                );
                                (
                                    browser.harness,
                                    s,
                                    name,
                                    session_row(s, date, time, p),
                                    ix == browser.session,
                                )
                            }
                            Self::Agents => {
                                let root = library.sessions.get(browser.session)?;
                                let (s, name, content) = browser.agent_row(root, ix, p)?;
                                (browser.harness, s, name, content, cursor == ix)
                            }
                            Self::Candidates => {
                                let col = statistics::candidate(browser, others, ix)?;
                                col.presentation(&browser.comparison, &view.time_zone, p)
                            }
                        };
                        let active = cursor == ix;
                        let button = Button::new(identity(harness, session))
                            .role(Role::ListBoxOption)
                            .accessibility_label(name)
                            .aria_selected(selected)
                            .aria_position_in_set(ix + 1)
                            .aria_size_of_set(count)
                            .when(active, |b| b.aria_active_descendant())
                            .focusable(false)
                            .w_full()
                            .rounded_md()
                            .border_1()
                            .border_color(if focused && active {
                                p.focus
                            } else {
                                gpui_kit::transparent_black()
                            })
                            .when(selected, |b| b.bg(p.selected))
                            .when(!selected, |b| b.hover(|s| s.bg(p.hover)))
                            .active(|s| s.bg(p.selected))
                            .child(content.w_full().line_height(rems(1.25)))
                            .on_click(cx.listener(move |view, event, window, cx| {
                                self.activate(ix, view, window, cx);
                                if self == Self::Sessions
                                    && matches!(event, gpui_kit::ClickEvent::Mouse(_))
                                {
                                    view.review.detect(&view.sources, cx);
                                }
                            }));
                        Some(div().px_2().py_0p5().child(button))
                    })
                    .collect()
            }),
        )
        .track_scroll(scroll)
        .size_full();
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .id(self.id())
                    .test_support()
                    .role(Role::ListBox)
                    .aria_label(label)
                    .track_focus(self.focus(view))
                    .size_full()
                    .on_key_down(cx.listener(move |view, event, window, cx| {
                        self.key(count, view, event, window, cx)
                    }))
                    .child(list),
            )
            .vertical_scrollbar(scroll)
    }
}

fn session_row(session: &Session, date: String, time: String, p: Palette) -> Div {
    div()
        .h_20()
        .px_3()
        .flex()
        .flex_col()
        .justify_center()
        .child(
            row()
                .justify_between()
                .child(div().font_weight(FontWeight::SEMIBOLD).child(date))
                .child(p.note(time)),
        )
        .child(
            row()
                .gap_2()
                .child(p.note(source(session)).flex_1().min_w_0().truncate())
                .when(!session.changes.is_empty(), |r| {
                    r.child(p.note(edits(session.changes.len())).flex_shrink_0())
                }),
        )
        .child(
            p.note(
                session
                    .changes
                    .last()
                    .map(|c| c.label.clone())
                    .unwrap_or_else(|| short_id(session)),
            )
            .truncate(),
        )
}
