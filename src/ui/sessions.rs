mod agents;
mod detail;
#[cfg(test)]
mod interaction;
pub(super) mod list;
mod measures;
pub(super) mod projects;
pub(super) mod search;
mod statistics;
pub(super) use statistics::Changes;
mod timeline;
use list::Threads;

use std::collections::BTreeSet;

use gpui_kit::{
    Context, Div, Focusable, Pixels, ScrollStrategy, UniformListScrollHandle, Window,
    component::{
        Disableable, Sizable,
        input::{Input, InputEvent, InputState},
        scroll::ScrollableElement,
    },
    div,
    prelude::*,
    rems,
};

use super::{
    AgentReplay, diff, heading,
    home::{edits, short_id},
    row,
    theme::{CODE, Palette},
    time,
};
use crate::imports::{DiffRequest, Harness, Inventory, Library, Session, Sources};

pub(super) enum DiffState {
    Absent,
    Loading,
    Ready(diff::Patch),
    Unreadable,
}

pub(super) struct Browser {
    pub(super) harness: Harness,
    agent: Option<usize>,
    parent_change: usize,
    pub(super) library: Option<Library>,
    pub(super) loading: bool,
    session: usize,
    section: usize,
    pub(super) change: usize,
    reviewing: bool,
    comparison: statistics::Comparison,
    timeline: timeline::Timeline,
    tree: agents::Tree,
    scroll: UniformListScrollHandle,
    search: Option<gpui_kit::Entity<InputState>>,
    query: String,
    results: Vec<usize>,
    detail_scroll: UniformListScrollHandle,
    cursor: usize,
    // L'ordre aplati est reconstruit uniquement quand la bibliothèque change.
    threads: Vec<(usize, Option<usize>)>,
    pub(super) diff: DiffState,
    displayed: Option<(usize, Option<usize>, usize)>,
    request_id: u64,
}

impl Browser {
    pub(super) fn with_search(
        mut self,
        window: &mut Window,
        cx: &mut Context<AgentReplay>,
    ) -> Self {
        let harness = self.harness;
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Rechercher un titre"));
        cx.subscribe_in(
            &input,
            window,
            move |view, input, event, window, cx| match event {
                InputEvent::Change => {
                    let zone = view.time_zone.clone();
                    let b = view.browser(harness);
                    b.query = input.read(cx).value().to_string();
                    b.filter(&zone);
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => {
                    let b = view.browser(harness);
                    if let Some(&ix) = b.results.first() {
                        b.select(ix, false);
                        window.focus(&view.list_focus, cx);
                        view.selection_changed(cx);
                    }
                }
                _ => {}
            },
        )
        .detach();
        self.search = Some(input);
        self
    }

    fn filter(&mut self, zone: &jiff::tz::TimeZone) {
        let Some(lib) = &self.library else { return };
        self.results = list::results(&lib.sessions, &self.query, zone);
        if !self.results.is_empty() {
            let ix = self.results.binary_search(&self.session).unwrap_or(0);
            self.scroll.scroll_to_item(ix, ScrollStrategy::Nearest);
        }
    }

    pub(super) fn review_target(&self) -> Option<crate::imports::InstructionRequest> {
        let library = self.library.as_ref()?;
        let root = library.sessions.get(self.session)?;
        let thread = self.agent.and_then(|i| root.agents.get(i)).unwrap_or(root);
        library.instruction_request(thread)
    }

    pub(super) fn statistics_key(&mut self, key: &str) -> bool {
        self.section == 2 && self.comparison.on_key(key)
    }

    pub(super) fn new(harness: Harness) -> Self {
        Self {
            harness,
            agent: None,
            parent_change: 0,
            library: None,
            loading: false,
            session: 0,
            section: 0,
            change: 0,
            reviewing: false,
            comparison: statistics::Comparison::default(),
            timeline: timeline::Timeline::default(),
            tree: agents::Tree::default(),
            scroll: UniformListScrollHandle::new(),
            search: None,
            query: String::new(),
            results: Vec::new(),
            detail_scroll: UniformListScrollHandle::new(),
            cursor: 0,
            threads: Vec::new(),
            diff: DiffState::Absent,
            displayed: None,
            request_id: 0,
        }
    }

    fn request_diff(&mut self, visible: bool) -> Option<(u64, DiffRequest)> {
        let selection =
            (visible && self.section == 1).then_some((self.session, self.agent, self.change));
        // Pendant l’actualisation, laisser lisible le diff déjà affiché.
        if self.displayed == selection {
            return None;
        }
        self.displayed = selection;
        self.request_id += 1;
        self.diff = DiffState::Absent;
        let (session, agent, change) = selection?;
        if self.loading {
            return None;
        }
        let library = self.library.as_ref()?;
        let root = library.sessions.get(session)?;
        let thread = match agent {
            Some(i) => root.agents.get(i)?,
            None => root,
        };
        let request = library.diff_request(thread.changes.get(change)?)?;
        self.diff = DiffState::Loading;
        Some((self.request_id, request))
    }

    fn receive_diff(&mut self, id: u64, diff: Option<diff::Patch>) -> bool {
        if id == self.request_id && matches!(self.diff, DiffState::Loading) {
            self.diff = diff.map_or(DiffState::Unreadable, DiffState::Ready);
            true
        } else {
            false
        }
    }

    pub(super) fn sync_diff(&mut self, visible: bool, cx: &mut Context<AgentReplay>) {
        self.sync_timeline(visible, cx);
        let Some((id, request)) = self.request_diff(visible) else {
            return;
        };
        let harness = self.harness;
        let read =
            cx.background_spawn(async move { request.read().as_deref().map(diff::Patch::parse) });
        cx.spawn(async move |view, cx| {
            let result = read.await;
            let _ = view.update(cx, |view, cx| {
                if view.browser(harness).receive_diff(id, result) {
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn load(&mut self, sources: Sources, cx: &mut Context<AgentReplay>) {
        let harness = self.harness;
        if self.loading {
            return;
        }
        self.loading = true;
        let import = cx.background_spawn(async move {
            open_library(sources, harness, std::env::var_os("PATH").as_deref())
        });
        cx.spawn(async move |view, cx| {
            let (library, rtk) = import.await;
            let _ = view.update(cx, |view, cx| {
                view.rtk = rtk;
                statistics::refresh(view.all_browsers_mut(), harness, library);
                view.refresh_projects();
                view.clear_when_idle(cx);
                #[cfg(test)]
                super::measurement::loaded(view);
                view.selection_changed(cx);
                view.search_metadata(cx);
            });
        })
        .detach();
    }

    fn replace_library(&mut self, library: Library) {
        self.displayed = None;
        self.diff = DiffState::Absent;
        let old = self
            .library
            .as_ref()
            .and_then(|lib| lib.sessions.get(self.session));
        let index = old.and_then(|selected| {
            library.sessions.iter().position(|s| {
                s.id == selected.id
                    && s.origin == selected.origin
                    && s.parent_id == selected.parent_id
            })
        });
        let root = index.and_then(|i| library.sessions.get(i));
        if !self
            .timeline
            .matches_sources(self.library.as_ref(), &library, root)
        {
            self.timeline = timeline::Timeline::default();
        }
        let old_agent = self.agent.and_then(|i| old?.agents.get(i));
        let agent =
            old_agent.and_then(|previous| root?.agents.iter().position(|a| a.id == previous.id));
        let selected = agent.and_then(|i| root?.agents.get(i)).or(root);
        let restore = |from: Option<&Session>, to: Option<&Session>, index: usize| {
            let previous = from?.changes.get(index)?;
            let next = &to?.changes;
            if next
                .get(index)
                .is_some_and(|change| change.same_edit(previous))
            {
                return Some(index);
            }
            next.iter().position(|change| change.same_edit(previous))
        };
        let previous = old_agent.or(old);
        let restored = restore(previous, selected, self.change);
        if self.section == 1
            && restored.is_none()
            && previous.is_some_and(|s| !s.changes.is_empty())
        {
            self.section = 0;
        }
        self.change = restored.unwrap_or(0);
        self.parent_change = restore(old, root, self.parent_change).unwrap_or(0);
        if root.is_none()
            || (self.agent.is_some() && agent.is_none())
            || (self.section == 3 && root.is_none_or(|s| s.agents.is_empty()))
        {
            self.comparison = statistics::Comparison::default();
            self.section = 0;
            self.change = 0;
        }
        self.session = index.unwrap_or(0);
        self.agent = agent;
        if self.section == 3
            && let Some(root) = root
        {
            let selected = self
                .tree
                .agent(self.cursor)
                .and_then(|i| old?.agents.get(i))
                .and_then(|previous| root.agents.iter().position(|a| a.id == previous.id));
            self.tree = agents::Tree::new(root);
            self.cursor = self.tree.position(selected);
            self.detail_scroll
                .scroll_to_item(self.cursor, ScrollStrategy::Nearest);
        } else if self.agent.is_some()
            && let Some(root) = root
        {
            self.tree = agents::Tree::new(root);
        } else {
            self.tree = agents::Tree::default();
        }
        self.threads = library
            .sessions
            .iter()
            .enumerate()
            .flat_map(|(ix, s)| {
                std::iter::once((ix, None)).chain((0..s.agents.len()).map(move |a| (ix, Some(a))))
            })
            .collect();
        self.library = Some(library);
        self.filter(&jiff::tz::TimeZone::system());
        self.loading = false;
    }

    pub(super) fn open_latest(&mut self) -> bool {
        if let Some(lib) = &self.library
            && let Some(index) = lib.latest_index()
        {
            self.select(index, true);
            self.open_timeline();
            return true;
        }
        false
    }

    pub(super) fn open_changes(&mut self) {
        self.timeline.in_diff = false;
        self.section = 1;
    }

    fn select(&mut self, index: usize, latest: bool) {
        let Some(session) = self
            .library
            .as_ref()
            .and_then(|lib| lib.sessions.get(index))
        else {
            return;
        };
        if self.session != index || self.agent.is_some() {
            self.comparison = statistics::Comparison::default();
            self.timeline = timeline::Timeline::default();
            self.tree = agents::Tree::default();
        } else if !latest {
            return;
        }
        if let Ok(ix) = self.results.binary_search(&index) {
            self.scroll.scroll_to_item(ix, ScrollStrategy::Nearest);
        }
        self.timeline.in_diff = false;
        self.session = index;
        self.agent = None;
        self.section = 0;
        self.change = if latest {
            session.changes.len().saturating_sub(1)
        } else {
            0
        };
        self.parent_change = 0;
        self.reset_cursor();
    }

    fn reset_cursor(&mut self) {
        self.cursor = 0;
        self.detail_scroll = UniformListScrollHandle::new();
    }

    pub(super) fn render(
        &self,
        view: &AgentReplay,
        cx: &Context<AgentReplay>,
        window: &Window,
        width: Pixels,
    ) -> Div {
        let p = Palette::current(cx);
        let rem = window.rem_size();
        let compact = width < rem * 61.;
        let panel = if view.visit.is_some() {
            rem * 0.
        } else {
            (rem * if compact { 15. } else { 17. }).min(width * 0.32)
        };
        let Some(library) = &self.library else {
            return div().p_7().child(p.status(
                "library-status",
                format!("Lecture des sessions {}…", self.harness.label()),
            ));
        };
        let sessions = &library.sessions;
        let sidebar = div()
            .w(panel)
            .flex_shrink_0()
            .flex()
            .flex_col()
            .bg(p.panel)
            .border_r_1()
            .border_color(p.line);
        let sidebar = if view.visit.is_some() {
            div()
        } else if let Some(projects) = view.projects.as_ref().filter(|_| view.in_project()) {
            sidebar.child(projects.sidebar(view, cx))
        } else {
            sidebar
                .child(
                    row()
                        .h(rems(3.75))
                        .flex_shrink_0()
                        .px_4()
                        .justify_between()
                        .child(
                            heading(format!("Sessions ({})", sessions.len()))
                                .min_w_0()
                                .truncate(),
                        )
                        .child(
                            p.button("reload", "Actualiser", cx, |v, cx| {
                                let harness = v.current_browser().harness;
                                v.reload_library(harness, cx)
                            })
                            .tooltip("Actualiser la bibliothèque (Ctrl+R)")
                            .loading(self.loading)
                            .disabled(self.loading || view.cache_action.busy()),
                        ),
                )
                .when(!sessions.is_empty(), |s| {
                    s.when_some(self.search.as_ref(), |s, input| {
                        s.child(
                            row()
                                .px_2()
                                .pb_2()
                                .gap_1()
                                .child(
                                    div().min_w_0().flex_1().child(
                                        Input::new(input)
                                            .small()
                                            .id("session-search")
                                            .aria_label("Rechercher un titre"),
                                    ),
                                )
                                .when(!self.query.is_empty(), |r| {
                                    let input = input.clone();
                                    r.child(
                                        gpui_kit::component::button::Button::new("search-clear")
                                            .small()
                                            .label("Effacer")
                                            .on_click(cx.listener(move |view, _, window, cx| {
                                                input.update(cx, |state, cx| {
                                                    state.set_value("", window, cx)
                                                });
                                                let zone = view.time_zone.clone();
                                                let b = view.current_browser();
                                                b.query.clear();
                                                b.filter(&zone);
                                                window.focus(&input.focus_handle(cx), cx);
                                                cx.notify();
                                            })),
                                    )
                                }),
                        )
                    })
                    .when(self.results.is_empty(), |s| {
                        s.child(
                            div()
                                .px_3()
                                .flex_1()
                                .child(p.status("search-empty", "Aucune session trouvée.")),
                        )
                    })
                    .when(!self.results.is_empty(), |s| {
                        s.child(Threads::Sessions.render(view, self.results.len(), cx))
                    })
                })
                .child(
                    p.note(time::label(&view.time_zone).to_owned())
                        .px_4()
                        .py_2p5()
                        .truncate()
                        .flex_shrink_0(),
                )
        };
        let mut detail = div().flex_1().min_w_0().min_h_0().flex().flex_col();
        if let Some(warning) = library.warnings.first() {
            let count = library.warnings.len();
            let text = if count > 1 {
                format!("{warning} ({count} alertes)")
            } else {
                warning.clone()
            };
            detail = detail.child(p.note(text).px_6().py_2());
        }
        if let Some(root) = sessions.get(self.session) {
            let session = self.agent.and_then(|i| root.agents.get(i)).unwrap_or(root);
            if let Some(scope) = agents::orphan_scope(root) {
                detail = detail.child(
                    div()
                        .px_4()
                        .pt_2()
                        .truncate()
                        .flex_shrink_0()
                        .child(p.status("orphan-scope", scope)),
                );
            }
            if self.agent.is_some() && !self.timeline.in_diff {
                detail = detail.child(
                    row()
                        .gap_4()
                        .pt_3()
                        .px_5()
                        .flex_shrink_0()
                        .child(
                            gpui_kit::component::button::Button::new("agents-back")
                                .label("← Sous-agents")
                                .track_focus(&view.back_focus)
                                .on_click(cx.listener(|view, _, window, cx| {
                                    let b = view.current_browser();
                                    b.back_to_agents();
                                    window.focus(&view.detail_focus, cx);
                                    view.selection_changed(cx);
                                })),
                        )
                        .child(heading(agent_label(session)).flex_1().min_w_0().truncate())
                        .child(self.thread_header(root, cx, p)),
                );
            }
            detail = detail.child(
                div()
                    .flex()
                    .flex_col()
                    .justify_center()
                    .flex_shrink_0()
                    .h(rems(3.75))
                    .px_4()
                    .gap_1()
                    .child(
                        p.tabs(
                            "section",
                            ["Synthèse", "Modifications", "Statistiques"]
                                .into_iter()
                                .map(gpui_kit::SharedString::from)
                                .chain((!session.agents.is_empty()).then(|| {
                                    gpui_kit::SharedString::from(format!(
                                        "Sous-agents ({})",
                                        session.agents.len()
                                    ))
                                })),
                            self.section,
                            cx,
                            |v, i, _| {
                                let browser = v.current_browser();
                                browser.reset_cursor();
                                if i == 3 {
                                    browser.open_agents();
                                } else if i == 1 {
                                    browser.open_changes();
                                } else if i == 0 && browser.timeline.in_diff {
                                    browser.return_to_timeline();
                                } else {
                                    browser.timeline.in_diff = false;
                                    browser.section = i;
                                }
                            },
                        )
                        .w_full()
                        .min_w_0(),
                    )
                    .child(
                        row()
                            .gap_2()
                            .child(detail::session_title(root, &view.time_zone))
                            .child(detail::model(session, compact, p))
                            .when(matches!(self.section, 0 | 2), |r| {
                                r.child(measures::controls(view, cx))
                            })
                            .when(!matches!(self.section, 0 | 2), |r| {
                                r.child(p.note(short_id(session)).truncate())
                            }),
                    ),
            );
            if view.color_picker.is_some() && matches!(self.section, 0 | 2) {
                detail = detail.child(measures::colors(view, session, cx, p));
            }
            let key = format!("{}:{}", list::identity(self.harness, session), self.section);
            detail = match self.section {
                1 => detail.child(self.changes(session, cx, view, width - panel, rem)),
                3 => detail.child(self.agents(session, view, cx, p)),
                2 if self.comparison.choosing => {
                    detail.child(self.comparison.picker(view, session, cx, p))
                }
                2 => detail.child(
                    super::reader::region(
                        key.into(),
                        "Statistiques du fil",
                        &self.comparison.scroll,
                        &view.detail_focus,
                        p.focus,
                    )
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.comparison.scroll)
                    .child(
                        self.comparison
                            .render(view, session, (width - panel) / rem, cx, p)
                            .pb_6(),
                    )
                    .vertical_scrollbar(&self.comparison.scroll),
                ),
                _ if view.indicators.detailed && self.timeline.showing_charts() => detail.child(
                    div()
                        .id(format!("detailed-{key}"))
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .h(rems(25.))
                                .child(self.timeline.render(view, session, key, cx, p, window)),
                        )
                        .child(
                            div()
                                .px_4()
                                .pb_5()
                                .child(statistics::details(view, session, p)),
                        ),
                ),
                _ => detail.child(self.timeline.render(view, session, key, cx, p, window)),
            };
        } else {
            let hint = match self.harness {
                Harness::Copilot => {
                    "Utilisez --copilot pour un journal ou --otel pour un export JSONL."
                }
                Harness::Codex => {
                    "Utilisez --codex pour un dossier de sessions ou un fichier JSONL."
                }
                Harness::Claude => {
                    "Utilisez --claude pour un dossier de projets ou un fichier JSONL."
                }
                Harness::Antigravity => {
                    "Utilisez --antigravity pour un dossier brain ou un fichier transcript.jsonl."
                }
            };
            detail = detail.child(
                div()
                    .p_7()
                    .child(heading(format!("Aucune session {}", self.harness.label())))
                    .child(div().mt_2().child(p.status("library-status", hint))),
            );
        }
        div().flex().flex_1().min_h_0().child(sidebar).child(detail)
    }

    fn changes(
        &self,
        session: &Session,
        cx: &Context<AgentReplay>,
        view: &AgentReplay,
        width: Pixels,
        rem: Pixels,
    ) -> Div {
        let p = Palette::current(cx);
        let Some(change) = session.changes.get(self.change) else {
            if self.reviewing
                && let Some((book, rule)) = view.review.selected_rule()
            {
                return div().flex_1().min_h_0().child(super::reader::document(
                    "rule-without-edit",
                    "Consigne du fil",
                    div()
                        .px_6()
                        .child(p.status("rule-source", format!("{}:{}", book.name(), rule.line)))
                        .child(heading(rule.text.clone())),
                ));
            }
            return div()
                .px_6()
                .py_4()
                .child(p.note("Aucune modification de fichier consignée pour cette session."));
        };
        let count = session.changes.len();
        let nav = row()
            .px_3()
            .gap_2p5()
            .pb_3()
            .flex_shrink_0()
            .when(self.timeline.in_diff, |bar| {
                bar.child(
                    gpui_kit::component::button::Button::new("timeline-back")
                        .label("← Timeline")
                        .on_click(cx.listener(|view, _, window, cx| {
                            view.current_browser().return_to_timeline();
                            view.focus_timeline(window, cx);
                            view.selection_changed(cx);
                        })),
                )
            })
            .child(
                heading(format!("Édition {} sur {count}", self.change + 1))
                    .flex_1()
                    .min_w_0()
                    .truncate(),
            )
            .child(p.button(
                "review",
                if self.reviewing {
                    "Voir le diff"
                } else {
                    "Règles"
                },
                cx,
                |v, _| {
                    let browser = v.current_browser();
                    browser.reviewing = !browser.reviewing;
                },
            ))
            .child(
                p.button("prev", "← Précédente", cx, |v, _| {
                    let b = v.current_browser();
                    b.change = b.change.saturating_sub(1);
                })
                .disabled(self.change == 0),
            )
            .child(
                p.button("next", "Suivante →", cx, |v, _| {
                    v.current_browser().change += 1
                })
                .disabled(self.change + 1 >= count),
            );
        if self.reviewing {
            return div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .child(nav)
                .child(view.review.render(view, session, self.change, cx));
        }
        let ctx = &change.context;
        let source = if ctx.at_call { "Appel" } else { "Confirmation" };
        let mut details = vec![format!("{source} · Événement {}", ctx.position)];
        if let Some(turn) = ctx.turn {
            details.push(format!("Tour {turn}"));
        }
        if let Some(at) = ctx
            .timestamp
            .as_deref()
            .and_then(|stamp| time::local(stamp, &view.time_zone))
        {
            details.push(at.strftime("%T").to_string());
        }
        details.extend(ctx.model.iter().chain(&ctx.tool).cloned());
        let mut observations = Vec::new();
        if let Some(tokens) = ctx.context_tokens {
            observations.push(format!("Dernier relevé de contexte · {tokens} tokens"));
        }
        if ctx.compactions > 0 {
            observations.push(format!("Compactages signalés · {}", ctx.compactions));
        }
        if !ctx.skills.is_empty() {
            observations.push(format!("Skills du tour · {}", ctx.skills.join(", ")));
        }
        let mut body = div().flex_1().min_h_0().flex().flex_col().child(nav).child(
            div()
                .px_6()
                .pb_2()
                .flex_shrink_0()
                .child(p.note(details.join(" · ")).truncate())
                .when(!observations.is_empty(), |d| {
                    d.child(p.note(observations.join(" · ")).truncate())
                }),
        );
        if change.partial && matches!(self.diff, DiffState::Ready(_)) {
            body = body.child(
                p.note("Diff partiel · Certains fichiers n’ont pas de contenu lisible.")
                    .px_6()
                    .pb_2(),
            );
        }
        if let DiffState::Ready(raw) = &self.diff {
            let key = format!(
                "diff:{}:{}:{:?}",
                list::identity(self.harness, session),
                ctx.position,
                ctx.timestamp
            );
            body = body.child(diff::viewer(
                key,
                raw,
                CODE[view.appearance.code],
                width,
                rem,
            ));
        } else {
            let message = match self.diff {
                _ if self.loading => "Actualisation de la session…",
                DiffState::Loading => "Chargement du diff…",
                DiffState::Unreadable => {
                    "Journal modifié ou inaccessible. Actualisez la bibliothèque."
                }
                _ => "Aucun diff lisible pour cette édition.",
            };
            body = body.child(
                div()
                    .flex_1()
                    .px_6()
                    .py_4()
                    .border_t_1()
                    .border_color(p.line)
                    .child(heading(change.label.clone()).truncate())
                    .child(div().mt_1p5().child(p.status("diff-status", message))),
            );
        }
        body.child(
            div()
                .px_4()
                .py_2p5()
                .border_t_1()
                .border_color(p.line)
                .truncate()
                .child(p.status("review-summary", view.review.summary()))
                .flex_shrink_0(),
        )
    }
}

fn open_library(
    sources: Sources,
    harness: Harness,
    path: Option<&std::ffi::OsStr>,
) -> (Library, bool) {
    use std::os::unix::fs::PermissionsExt;
    let rtk = path.is_some_and(|path| {
        std::env::split_paths(path)
            .filter(|dir| dir.is_absolute())
            .any(|dir| {
                dir.join("rtk")
                    .metadata()
                    .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
            })
    });
    (sources.open(harness), rtk)
}

fn agent_label(agent: &Session) -> String {
    agent
        .agent_name
        .clone()
        .unwrap_or_else(|| format!("Agent {}", agent.id.rsplit('-').next().unwrap_or_default()))
}

fn models(session: &Session) -> String {
    match session.models.len() {
        0 => "—".into(),
        1 => session.models.first().unwrap().clone(),
        _ => session
            .models
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(", "),
    }
}

fn context(session: &Session, p: Palette) -> Div {
    div()
        .px_6()
        .child(
            p.note(format!(
                "{}  ·  {}  ·  {}",
                session.source(),
                session.systems.label(),
                session.id
            ))
            .mb_3(),
        )
        .child(entry(p, "Modèles", &session.models))
        .child(inventory(
            p,
            "Skills",
            &session.skills,
            ["Disponibles", "Chargés", "Invoqués"],
        ))
        .child(inventory(
            p,
            "MCP",
            &session.mcp,
            ["Serveurs déclarés", "Serveurs chargés", "Outils appelés"],
        ))
        .child(inventory(
            p,
            "Outils",
            &session.tools,
            ["Disponibles", "Chargés", "Appelés"],
        ))
        .child(
            p.note("La vue Modifications détaille le contexte observé pour chaque édition.")
                .mt_5(),
        )
}

fn inventory(p: Palette, title: &'static str, data: &Inventory, labels: [&'static str; 3]) -> Div {
    let rows = labels
        .into_iter()
        .zip([&data.available, &data.loaded, &data.invoked])
        .filter(|(_, values)| !values.is_empty())
        .map(|(label, values)| entry(p, label, values))
        .collect::<Vec<_>>();
    div()
        .mt_3()
        .pt_3()
        .border_t_1()
        .border_color(p.line)
        .child(heading(title))
        .when(rows.is_empty(), |section| {
            section.child(p.note("Non renseigné").mt_1p5())
        })
        .children(rows)
}

fn entry(p: Palette, title: &'static str, values: &BTreeSet<String>) -> Div {
    let text = if values.is_empty() {
        "Non renseigné".to_owned()
    } else {
        values
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(", ")
    };
    div()
        .flex()
        .mt_1p5()
        .gap_3()
        .child(p.note(title).w(rems(7.75)).flex_shrink_0())
        .child(
            div()
                .flex_1()
                .min_w_0()
                .line_height(rems(1.25))
                .when(values.is_empty(), |s| s.text_color(p.muted))
                .child(text),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_visible_edit_receives_its_diff_even_after_reopening_it() {
        let sources = Sources::parse(
            ["--codex", "tests/fixtures/codex"]
                .into_iter()
                .map(String::from),
        )
        .unwrap();
        let mut browser = Browser::new(Harness::Codex);
        browser.replace_library(sources.load(Harness::Codex));
        assert!(browser.request_diff(false).is_none());
        browser.open_latest();
        browser.section = 1;
        let (old, pending) = browser.request_diff(true).unwrap();
        assert!(matches!(browser.diff, DiffState::Loading));
        assert!(browser.request_diff(true).is_none());
        browser.select(1, false);
        assert!(browser.request_diff(true).is_none());
        browser.section = 1;
        let (active, current) = browser.request_diff(true).unwrap();
        let current = current.read().unwrap();
        assert!(current.contains("+    stock > 0"));
        assert!(browser.receive_diff(active, Some(diff::Patch::parse(&current))));
        assert!(!browser.receive_diff(old, pending.read().as_deref().map(diff::Patch::parse)));
        assert!(matches!(&browser.diff, DiffState::Ready(text) if !text.is_empty()));
        assert!(browser.request_diff(false).is_none());
        let (reopened, _) = browser.request_diff(true).unwrap();
        browser.receive_diff(active, Some(diff::Patch::parse("ancienne édition")));
        assert!(matches!(browser.diff, DiffState::Loading));
        browser.receive_diff(reopened, None);
        assert!(matches!(browser.diff, DiffState::Unreadable));
    }

    #[test]
    fn home_opens_latest_parent_summary_with_or_without_edits() {
        let sources = Sources::parse(
            [
                "--copilot",
                "tests/fixtures/copilot",
                "--otel",
                "tests/fixtures/copilot/otel.jsonl",
                "--codex",
                "tests/fixtures/codex",
            ]
            .into_iter()
            .map(String::from),
        )
        .unwrap();
        let mut copilot = Browser::new(Harness::Copilot);
        copilot.replace_library(sources.clone().load(Harness::Copilot));
        copilot.select(1, false);
        copilot.open_latest();
        assert_eq!(
            (copilot.session, copilot.section, copilot.change),
            (0, 0, 1)
        );
        assert!(copilot.request_diff(true).is_none());
        assert!(matches!(copilot.diff, DiffState::Absent));
        let mut codex = Browser::new(Harness::Codex);
        codex.replace_library(sources.load(Harness::Codex));
        codex.agent = Some(0);
        codex.open_latest();
        assert_eq!((codex.session, codex.agent, codex.section), (0, None, 0));
        let latest = &mut codex.library.as_mut().unwrap().sessions[0];
        assert_eq!(latest.id, "demo-panier");
        latest.changes.clear();
        codex.open_latest();
        assert_eq!((codex.section, codex.change), (0, 0));
    }

    #[test]
    fn refresh_tracks_the_agent_and_change_across_reordering_and_removal() {
        let sources = Sources::parse(
            ["--codex", "tests/fixtures/codex"]
                .into_iter()
                .map(String::from),
        )
        .unwrap();
        let load = || sources.clone().load(Harness::Codex);
        let mut browser = Browser::new(Harness::Codex);
        browser.replace_library(load());
        browser.open_agents();
        browser.cursor = 1;
        let mut reordered = load();
        reordered.sessions[0].agents.reverse();
        browser.replace_library(reordered);
        assert_eq!(browser.cursor, 2);
        browser.replace_library(load());
        assert_eq!(browser.cursor, 1);
        browser.agent = Some(1);
        browser.section = 1;
        browser.change = 1;
        let mut reordered = load();
        reordered.sessions[0].agents[1].changes.reverse();
        reordered.sessions[0].agents.reverse();
        reordered.sessions.reverse();
        browser.replace_library(reordered);
        assert_eq!(
            (
                browser.session,
                browser.agent,
                browser.section,
                browser.change
            ),
            (1, Some(0), 1, 0)
        );
        let mut no_children = load();
        no_children.sessions[0].agents.clear();
        browser.replace_library(no_children);
        assert_eq!(
            (
                browser.session,
                browser.agent,
                browser.section,
                browser.change
            ),
            (0, None, 0, 0)
        );
    }
}
