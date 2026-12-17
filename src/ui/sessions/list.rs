use super::{AgentReplay, Browser, Harness, Palette, Session, edits, row, statistics, time};
use gpui_kit::{
    Context, Div, FocusHandle, FontWeight, KeyDownEvent, Role, ScrollStrategy, TestSupportExt,
    UniformListScrollHandle, Window, base::Button, component::scroll::ScrollableElement, div,
    prelude::*, rems, uniform_list,
};
use std::ops::Range;

pub(in crate::ui) fn title(session: &Session, zone: &jiff::tz::TimeZone) -> String {
    session.title.clone().unwrap_or_else(|| {
        let last = session.activity_at();
        time::short_activity(
            if last.is_empty() {
                &session.started_at
            } else {
                last
            },
            zone,
        )
    })
}

pub(super) fn results(sessions: &[Session], query: &str, zone: &jiff::tz::TimeZone) -> Vec<usize> {
    if query.trim().is_empty() {
        return (0..sessions.len()).collect();
    }
    let query = fold(query.trim());
    sessions
        .iter()
        .enumerate()
        .filter_map(|(ix, s)| fold(&title(s, zone)).contains(&query).then_some(ix))
        .collect()
}

pub(super) fn fold(value: &str) -> String {
    value
        .chars()
        .flat_map(char::to_lowercase)
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
            'ç' => 'c',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ñ' => 'n',
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            'ý' | 'ÿ' => 'y',
            c => c,
        })
        .collect::<String>()
        .replace('œ', "oe")
        .replace('æ', "ae")
}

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

pub(super) fn destination(
    key: &str,
    scroll: &UniformListScrollHandle,
    ix: usize,
    count: usize,
) -> Option<usize> {
    let page = || {
        let state = scroll.0.borrow();
        state
            .last_item_size
            .map(|size| (state.base_handle.bounds().size.height / size.item.height) as usize)
            .unwrap_or(1)
            .max(1)
    };
    Some(match key {
        "up" => ix.saturating_sub(1),
        "down" => (ix + 1).min(count - 1),
        "home" => 0,
        "end" => count - 1,
        "pageup" => ix.saturating_sub(page()),
        "pagedown" => ix.saturating_add(page()).min(count - 1),
        _ => return None,
    })
}

pub(super) struct Item {
    pub id: String,
    pub label: String,
    pub selected: bool,
    pub content: Div,
}

impl Item {
    pub(super) fn button(
        self,
        ix: usize,
        count: usize,
        cursor: usize,
        focused: bool,
        p: Palette,
    ) -> Button {
        let Self {
            id,
            label: name,
            content,
            selected,
        } = self;
        let active = cursor == ix;
        Button::new(id)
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
    }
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
            Self::Sessions => browser.results.binary_search(&browser.session).unwrap_or(0),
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
                let Some(&ix) = browser.results.get(ix) else {
                    return;
                };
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
        let key = event.keystroke.key.as_str();
        if matches!(key, "enter" | "space") {
            cx.stop_propagation();
            if !event.is_held {
                self.activate(ix, view, window, cx);
            }
            return;
        }
        let Some(next) = destination(key, scroll, ix, count) else {
            return;
        };
        cx.stop_propagation();
        scroll.scroll_to_item(next, ScrollStrategy::Nearest);
        if self == Self::Sessions {
            if let Some(&index) = browser.results.get(next)
                && index != browser.session
            {
                browser.select(index, false);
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
                                let index = *browser.results.get(ix)?;
                                let s = library.sessions.get(index)?;
                                let (date, time) = time::activity(s.activity_at(), &view.time_zone);
                                let title = title(s, &view.time_zone);
                                let id = if s.changes.is_empty() {
                                    String::new()
                                } else {
                                    format!(", {}", s.id)
                                };
                                let name = format!(
                                    "{title}, {date} {time} {}, {} · {}, {}{id}",
                                    time::label(&view.time_zone),
                                    source(s),
                                    s.systems.label(),
                                    edits(s.changes.len())
                                );
                                (
                                    browser.harness,
                                    s,
                                    name,
                                    session_row(s, date, time, title, p),
                                    index == browser.session,
                                )
                            }
                            Self::Agents => {
                                let root = library.sessions.get(browser.session)?;
                                let (s, name, content) =
                                    browser.agent_row(root, ix, p, &view.time_zone)?;
                                (browser.harness, s, name, content, cursor == ix)
                            }
                            Self::Candidates => {
                                let col = statistics::candidate(browser, others, ix)?;
                                col.presentation(&browser.comparison, &view.time_zone, p)
                            }
                        };
                        let button = Item {
                            id: identity(harness, session),
                            label: name,
                            content,
                            selected,
                        }
                        .button(ix, count, cursor, focused, p)
                        .on_click(cx.listener(
                            move |view, event, window, cx| {
                                self.activate(ix, view, window, cx);
                                if self == Self::Sessions
                                    && matches!(event, gpui_kit::ClickEvent::Mouse(_))
                                {
                                    view.review.detect(&view.sources, cx);
                                }
                            },
                        ));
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

fn session_row(session: &Session, date: String, time: String, title: String, p: Palette) -> Div {
    let known = session.systems.known();
    let mixed = known.is_some() && session.systems.has_unknown();
    div()
        .h(rems(6.5))
        .px_3()
        .flex()
        .flex_col()
        .justify_center()
        .child(
            div()
                .id("row-title")
                .test_support()
                .font_weight(FontWeight::SEMIBOLD)
                .line_clamp(2)
                .child(title),
        )
        .when(!session.changes.is_empty() || mixed, |d| {
            d.child(
                row()
                    .gap_1()
                    .when(!session.changes.is_empty(), |r| {
                        r.child(p.note(session.id.clone()).text_xs().min_w_0().truncate())
                    })
                    .when(mixed, |r| {
                        r.child(p.note("Système inconnu").text_xs().flex_shrink_0())
                    }),
            )
        })
        .child(
            row()
                .gap_1()
                .child(p.note(source(session)).text_xs().min_w_0().truncate())
                .child(
                    p.note(format!("· {}", known.unwrap_or("Système inconnu")))
                        .text_xs()
                        .flex_shrink_0(),
                ),
        )
        .child(
            row()
                .gap_2()
                .child(
                    p.note(format!("{date} {time}"))
                        .flex_1()
                        .min_w_0()
                        .truncate(),
                )
                .when(!session.changes.is_empty(), |r| {
                    r.child(p.note(edits(session.changes.len())).flex_shrink_0())
                }),
        )
}
