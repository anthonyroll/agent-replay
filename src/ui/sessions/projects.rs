mod links;
mod optimization;
mod worktrees;
use super::{
    AgentReplay, Browser, Harness, Palette, Session, edits, heading, list, row, statistics, time,
};
use crate::ui::Page;
use gpui_kit::{
    Context, Div, Entity, FocusHandle, KeyDownEvent, Role, ScrollStrategy, TestSupportExt,
    UniformListScrollHandle, Window,
    component::{
        Disableable, Sizable,
        input::{Input, InputEvent, InputState},
        scroll::ScrollableElement,
    },
    div,
    prelude::*,
    rems, uniform_list,
};
use jiff::civil::Date;
use std::{collections::BTreeSet, ops::Range};
use worktrees::Worktrees;

#[derive(Clone, Default, PartialEq, Eq)]
enum Project {
    #[default]
    All,
    Unassigned,
    Root(String),
}

impl Project {
    fn item(&self, assigning: bool, selected: bool, trees: &Worktrees, p: Palette) -> list::Item {
        let name = match self {
            Self::All if assigning => "Automatique",
            Self::All => "Tous les projets",
            Self::Unassigned => "Sans projet",
            Self::Root(path) => worktrees::name(path),
        };
        let mut content = div()
            .flex()
            .flex_col()
            .justify_center()
            .px_2()
            .h(rems(if assigning { 2.5 } else { 3.5 }));
        let title = heading(name.to_owned()).truncate().min_w_0().flex_1();
        let (key, label) = if let Self::Root(path) = self {
            let count = trees.count(path);
            let badge = match count {
                0 => None,
                1 => Some("1 worktree".to_owned()),
                n => Some(format!("{n} worktrees")),
            };
            let label = match &badge {
                Some(text) => format!("{name}, {text}, {path}"),
                None => path.clone(),
            };
            content = content
                .child(row().gap_1().child(title).when_some(badge, |r, text| {
                    r.child(p.note(text).text_xs().flex_shrink_0())
                }))
                .child(
                    p.note(wrap_path(path))
                        .text_xs()
                        .line_height(rems(1.))
                        .line_clamp(if assigning { 1 } else { 2 }),
                );
            (path.as_str(), label)
        } else {
            content = content.child(row().child(title));
            (name, name.to_owned())
        };
        list::Item {
            id: format!("root-{key}"),
            label,
            content,
            selected,
        }
    }

    fn matches(&self, root: Option<&str>) -> bool {
        match self {
            Self::All => true,
            Self::Unassigned => root.is_none(),
            Self::Root(path) => Some(path.as_str()) == root,
        }
    }

    fn preview(&self, p: Palette) -> Option<Div> {
        let Self::Root(path) = self else { return None };
        if path.chars().count() <= 22 {
            return None;
        }
        let content = p
            .note(wrap_path(path))
            .px_2()
            .id("project-path")
            .test_support()
            .role(Role::Status)
            .aria_label(path.clone());
        Some(
            div()
                .h(rems(4.))
                .flex_shrink_0()
                .child(crate::ui::reader::document(
                    format!("project-preview-{path}"),
                    "Chemin du projet",
                    div().child(content),
                )),
        )
    }
}

fn wrap_path(path: &str) -> String {
    path.replace('/', "/\u{200b}").replace('\\', "\\\u{200b}")
}

fn root(session: &Session) -> Option<&str> {
    match session.roots.len() {
        1 => session.roots.keys().next().map(String::as_str),
        _ => None,
    }
}

#[derive(Default)]
struct Position {
    cursor: usize,
    scroll: UniformListScrollHandle,
}

#[derive(Default)]
struct Filters {
    selected: Project,
    harness: Option<Harness>,
    from: Option<Date>,
    until: Option<Date>,
    error: Option<&'static str>,
}

impl Filters {
    fn dates(&mut self, values: [&str; 2]) {
        let parse = |text: &str| match text.trim() {
            "" => Ok(None),
            value if value.len() == 10 => value.parse::<Date>().map(Some).map_err(|_| ()),
            _ => Err(()),
        };
        self.error = match values.map(parse) {
            [Ok(Some(a)), Ok(Some(b))] if a > b => Some("La fin précède le début."),
            [Ok(a), Ok(b)] => {
                self.from = a;
                self.until = b;
                None
            }
            _ => Some("Saisissez les dates au format AAAA-MM-JJ."),
        };
    }

    fn includes(&self, s: &Session, zone: &jiff::tz::TimeZone) -> bool {
        if self.from.is_none() && self.until.is_none() {
            return true;
        }
        let Some(last) = time::local(s.activity_at(), zone) else {
            return false;
        };
        let first = time::local(s.first_activity_at(), zone).unwrap_or(last);
        self.from.is_none_or(|from| last.date() >= from)
            && self.until.is_none_or(|until| first.date() <= until)
    }
}

pub(in crate::ui) struct Projects {
    optimization: optimization::Panel,
    choices: Vec<Project>,
    worktrees: Worktrees,
    filters: Filters,
    dates: [Entity<InputState>; 2],
    roots: Position,
    sessions: Position,
    rows: Vec<(Harness, usize)>,
    undated: usize,
    opened: Option<String>,
    links: links::Links,
    assign_focus: FocusHandle,
    assigning: Option<Position>,
}

fn library(browsers: [&Browser; 4], harness: Harness) -> &[Session] {
    AgentReplay::browsers_for(browsers, harness)
        .0
        .library
        .as_ref()
        .map_or(&[], |lib| lib.sessions.as_slice())
}

impl AgentReplay {
    pub(in crate::ui) fn review_project<'a>(
        &'a self,
        harness: Harness,
        session: &'a Session,
    ) -> Option<&'a str> {
        let path = self.search_project(harness, session)?;
        Some(
            self.projects
                .as_ref()
                .map_or(path, |p| p.worktrees.project(path)),
        )
    }

    pub(super) fn search_project<'a>(
        &'a self,
        harness: Harness,
        s: &'a Session,
    ) -> Option<&'a str> {
        match &self.projects {
            Some(projects) => projects.links.root(harness, s),
            None => root(s),
        }
    }

    pub(in crate::ui) fn cancel_assignment(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if let Some(projects) = &mut self.projects
            && projects.assigning.take().is_some()
        {
            window.focus(&projects.assign_focus, cx);
            return true;
        }
        false
    }

    pub(in crate::ui) fn in_project(&self) -> bool {
        self.projects.as_ref().is_some_and(|p| p.opened.is_some())
    }

    pub(in crate::ui) fn project_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.current_browser().agent.is_some() {
            self.current_browser().back_to_agents();
        } else {
            self.projects.as_mut().unwrap().leave_session();
            self.page = Page::Projects;
        }
        if self.page == Page::Projects && self.projects.as_ref().unwrap().rows.is_empty() {
            window.focus(&self.list_focus, cx);
        } else {
            window.focus(&self.detail_focus, cx);
        }
        self.selection_changed(cx);
    }

    pub(in crate::ui) fn open_projects(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.projects.is_none() {
            let dates = std::array::from_fn(|_| {
                let input = cx.new(|cx| InputState::new(window, cx).placeholder("AAAA-MM-JJ"));
                cx.subscribe(&input, |view, _, event, cx| {
                    if matches!(event, InputEvent::Change) {
                        view.apply_filters(cx);
                    }
                })
                .detach();
                input
            });
            self.projects = Some(Projects {
                optimization: optimization::Panel::new(window, cx),
                choices: Vec::new(),
                worktrees: Worktrees::default(),
                dates,
                filters: Filters::default(),
                rows: Vec::new(),
                undated: 0,
                opened: None,
                links: links::Links::default(),
                assign_focus: cx.focus_handle().tab_stop(true),
                assigning: None,
                sessions: Position::default(),
                roots: Position::default(),
            });
            self.refresh_projects();
            self.sync_links(false, cx);
        }
    }

    fn apply_filters(&mut self, cx: &mut Context<Self>) {
        let mut projects = self.projects.take().unwrap();
        let values = projects
            .dates
            .each_ref()
            .map(|input| input.read(cx).value());
        projects
            .filters
            .dates(values.each_ref().map(|v| v.as_ref()));
        projects.sessions = Position::default();
        projects.filter(self);
        self.projects = Some(projects);
        cx.notify();
    }

    pub(in crate::ui) fn refresh_projects(&mut self) {
        self.changes.invalidate();
        let Some(mut projects) = self.projects.take() else {
            return;
        };
        let browsers = self.all_browsers();
        let mut roots = BTreeSet::new();
        for b in browsers {
            for s in b.library.as_ref().into_iter().flat_map(|lib| &lib.sessions) {
                roots.extend(s.roots.keys().map(String::as_str));
                if let Some(path) = projects.links.root(b.harness, s) {
                    roots.insert(path);
                }
            }
        }
        if let Project::Root(path) = &projects.filters.selected {
            roots.insert(path);
        }
        projects.worktrees = Worktrees::group(&roots);
        let roots = roots
            .into_iter()
            .map(|path| projects.worktrees.project(path))
            .collect::<BTreeSet<_>>();
        projects.choices = [Project::All, Project::Unassigned]
            .into_iter()
            .chain(roots.into_iter().map(|s| Project::Root(s.to_owned())))
            .collect();
        if let Project::Root(path) = &projects.filters.selected {
            projects.filters.selected = Project::Root(projects.worktrees.project(path).to_owned());
        }
        projects.assigning = None;
        projects.roots.cursor = projects
            .choices
            .iter()
            .position(|p| p == &projects.filters.selected)
            .unwrap_or(0);
        projects.filter(self);
        if let Some(id) = &projects.opened {
            let current = self.browsers().0;
            let session = current
                .library
                .as_ref()
                .and_then(|lib| lib.sessions.get(current.session));
            if session.is_none_or(|s| list::identity(current.harness, s) != *id) {
                projects.leave_session();
                self.page = Page::Projects;
            } else if let Some(ix) = projects
                .rows
                .iter()
                .position(|row| *row == (current.harness, current.session))
                && projects.sessions.cursor != ix
            {
                projects.sessions.cursor = ix;
                projects
                    .sessions
                    .scroll
                    .scroll_to_item(ix, ScrollStrategy::Nearest);
            }
        }
        self.projects = Some(projects);
    }
}

impl Projects {
    pub(in crate::ui) fn invalidate_optimization(&mut self) {
        self.optimization.invalidate();
    }

    fn assignment(&self) -> Project {
        self.links
            .choice(self.opened.as_ref().unwrap(), &self.worktrees)
    }

    pub(in crate::ui) fn leave_session(&mut self) {
        self.opened = None;
        self.assigning = None;
    }

    pub(super) fn sidebar(&self, view: &AgentReplay, cx: &Context<AgentReplay>) -> Div {
        let p = Palette::current(cx);
        let browser = view.browsers().0;
        let s = &browser.library.as_ref().unwrap().sessions[browser.session];
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap_2()
            .py_3()
            .px_3()
            .when(browser.agent.is_none(), |panel| {
                panel.child(
                    gpui_kit::component::button::Button::new("projects-back")
                        .label("← Projets")
                        .on_click(cx.listener(|view, _, window, cx| view.project_back(window, cx))),
                )
            })
            .child(heading(list::title(s, &view.time_zone)).truncate())
            .child(p.note(s.id.clone()).truncate())
            .child(
                p.note(format!("{} · {}", s.source(), s.systems.label()))
                    .truncate(),
            )
            .child(p.note(self.links.label(browser.harness, s)).truncate())
            .when_some(self.links.error, |d, error| d.child(p.note(error)))
            .when(browser.agent.is_none(), |panel| {
                panel
                    .child(
                        gpui_kit::component::button::Button::new("project-assign")
                            .small()
                            .outline()
                            .track_focus(&self.assign_focus)
                            .label(if self.assigning.is_some() {
                                "Annuler"
                            } else {
                                "Modifier le projet…"
                            })
                            .aria_expanded(self.assigning.is_some())
                            .disabled(
                                self.links.busy || self.links.error.is_some() || view.loading(),
                            )
                            .on_click(cx.listener(|view, _, window, cx| {
                                if !view.cancel_assignment(window, cx) {
                                    let projects = view.projects.as_mut().unwrap();
                                    let choice = projects.assignment();
                                    let cursor = projects
                                        .choices
                                        .iter()
                                        .position(|p| *p == choice)
                                        .unwrap_or_default();
                                    let scroll = UniformListScrollHandle::new();
                                    scroll.scroll_to_item(cursor, ScrollStrategy::Nearest);
                                    projects.assigning = Some(Position { cursor, scroll });
                                    window.focus(&view.list_focus, cx);
                                }
                                cx.notify();
                            })),
                    )
                    .when_some(self.assigning.as_ref(), |panel, pos| {
                        panel
                            .child(Pane::Assignment.render(view, self.choices.len(), cx))
                            .children(self.choices[pos.cursor].preview(p))
                    })
            })
    }

    fn filter(&mut self, view: &AgentReplay) {
        self.optimization.invalidate();
        let browsers = view.all_browsers();
        self.rows.clear();
        self.undated = 0;
        if self.filters.error.is_some() {
            return;
        }
        for browser in browsers {
            if self.filters.harness.is_some_and(|h| h != browser.harness) {
                continue;
            }
            let Some(lib) = &browser.library else {
                continue;
            };
            for (ix, session) in lib.sessions.iter().enumerate() {
                let project = self
                    .links
                    .root(browser.harness, session)
                    .map(|path| self.worktrees.project(path));
                if !self.filters.selected.matches(project) {
                    continue;
                }
                if self.filters.includes(session, &view.time_zone) {
                    self.rows.push((browser.harness, ix));
                } else if session.activity_at().is_empty() {
                    self.undated += 1;
                }
            }
        }
        let activity = |&(h, ix): &(Harness, usize)| library(browsers, h)[ix].activity_at();
        self.rows.sort_by(|a, b| activity(b).cmp(activity(a)));
        self.sessions.cursor = self.sessions.cursor.min(self.rows.len().saturating_sub(1));
    }

    pub(in crate::ui) fn render(&self, view: &AgentReplay, cx: &Context<AgentReplay>) -> Div {
        let p = Palette::current(cx);
        let busy = view.loading();
        let panel = || div().flex().flex_col().min_h_0().min_w_0();
        let toolbar = || row().flex_shrink_0().px_4().h_10().gap_2();
        let selected = Harness::ALL
            .iter()
            .position(|h| Some(*h) == self.filters.harness)
            .map_or(0, |i| i + 1);
        let field = |ix: usize, id: &'static str, label: &'static str| {
            row().gap_1().child(p.note(label)).child(
                div()
                    .w(rems(7.5))
                    .child(Input::new(&self.dates[ix]).id(id).aria_label(label).small()),
            )
        };
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .child(
                panel()
                    .w(rems(15.))
                    .flex_shrink_0()
                    .bg(p.panel)
                    .border_r_1()
                    .border_color(p.line)
                    .child(
                        toolbar().justify_between().child(heading("Projets")).child(
                            p.button("projects-reload", "Actualiser", cx, AgentReplay::reload)
                                .loading(busy)
                                .disabled(busy || view.cache_action.busy()),
                        ),
                    )
                    .child(Pane::Roots.render(view, self.choices.len(), cx))
                    .children(self.choices[self.roots.cursor].preview(p))
                    .when(self.undated > 0, |panel| {
                        panel.child(div().px_4().child(p.status(
                            "projects-undated",
                            format!("Sans date · {} hors filtre", self.undated),
                        )))
                    })
                    .child(
                        p.note(time::label(&view.time_zone).to_owned())
                            .truncate()
                            .px_4()
                            .py_2(),
                    ),
            )
            .child(
                panel()
                    .flex_1()
                    .child(
                        toolbar()
                            .justify_between()
                            .child(p.tabs(
                                "projects-harness",
                                ["Tous", "Copilot", "Codex", "Claude", "Antigravity"].into_iter(),
                                selected,
                                cx,
                                |view, ix, cx| {
                                    view.projects.as_mut().unwrap().filters.harness =
                                        ix.checked_sub(1).map(|i| Harness::ALL[i]);
                                    view.apply_filters(cx);
                                },
                            ))
                            .child(p.status(
                                "projects-count",
                                format!("Sessions ({})", self.rows.len()),
                            )),
                    )
                    .child(
                        toolbar()
                            .child(field(0, "projects-from", "Du"))
                            .child(field(1, "projects-until", "Au"))
                            .child(
                                gpui_kit::component::button::Button::new("projects-clear")
                                    .small()
                                    .label("Réinitialiser")
                                    .on_click(cx.listener(|view, _, window, cx| {
                                        let projects = view.projects.as_mut().unwrap();
                                        projects.filters = Filters::default();
                                        projects.roots = Position::default();
                                        for input in projects.dates.clone() {
                                            input.update(cx, |input, cx| {
                                                input.set_value("", window, cx)
                                            });
                                        }
                                        view.apply_filters(cx);
                                    })),
                            ),
                    )
                    .child(if let Some(error) = self.filters.error {
                        div().p_4().child(p.status("projects-error", error))
                    } else if self.rows.is_empty() {
                        div().p_4().child(p.status(
                            "projects-empty",
                            if busy {
                                "Lecture des sessions…"
                            } else {
                                "Aucune session. Modifiez ou réinitialisez les filtres."
                            },
                        ))
                    } else if view.page == Page::Optimization {
                        self.optimization.render(self, view, cx)
                    } else {
                        Pane::Sessions.render(view, self.rows.len(), cx)
                    }),
            )
    }

    fn session_row(&self, view: &AgentReplay, ix: usize, p: Palette) -> (String, String, Div) {
        let (harness, index) = self.rows[ix];
        let s = &library(view.all_browsers(), harness)[index];
        let (day, at) = time::activity(s.activity_at(), &view.time_zone);
        let (first, start) = time::activity(s.first_activity_at(), &view.time_zone);
        let period = if first == day && start == at {
            format!("{day} {at}")
        } else {
            format!("{first} {start} → {day} {at}")
        };
        let title = list::title(s, &view.time_zone);
        let source = if harness == Harness::Copilot {
            format!("Copilot CLI · {}", s.source())
        } else {
            s.source().to_owned()
        };
        let source = format!("{source} · {}", s.systems.label());
        let project = self.links.label(harness, s);
        let tokens = if s.stats.ambiguous_usage {
            "—".into()
        } else {
            statistics::format_metric(s.stats.consumed_tokens(), false)
        };
        let changes = match (s.native, s.stats.incomplete, s.changes.len()) {
            (false, _, 0) | (_, true, 0) => "Éditions inconnues".into(),
            (_, true, n) => format!("{} *", edits(n)),
            (_, false, n) => edits(n),
        };
        let counts = format!("{tokens} tokens · {changes}");
        let label = format!("{title}, {}, {period}, {source}, {project}, {counts}", s.id);
        let content = div()
            .flex()
            .flex_col()
            .px_3()
            .justify_center()
            .h(rems(5.75))
            .child(
                row()
                    .gap_2()
                    .child(heading(title).truncate().flex_1().min_w_0())
                    .child(p.note(s.id.clone()).truncate().max_w(rems(13.))),
            )
            .child(
                row()
                    .gap_2()
                    .justify_between()
                    .child(div().truncate().child(period))
                    .child(p.note(counts).flex_shrink_0()),
            )
            .child(p.note(source).truncate())
            .child(p.note(project).truncate());
        (list::identity(harness, s), label, content)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pane {
    Roots,
    Sessions,
    Assignment,
}

impl Pane {
    fn position(self, projects: &mut Projects) -> &mut Position {
        match self {
            Self::Roots => &mut projects.roots,
            Self::Sessions => &mut projects.sessions,
            Self::Assignment => projects.assigning.as_mut().unwrap(),
        }
    }

    fn activate(
        self,
        ix: usize,
        view: &mut AgentReplay,
        window: &mut Window,
        cx: &mut Context<AgentReplay>,
    ) {
        let mut projects = view.projects.take().unwrap();
        self.position(&mut projects).cursor = ix;
        match self {
            Self::Roots => {
                projects.filters.selected = projects.choices[ix].clone();
                projects.sessions = Position::default();
                projects.filter(view);
                window.focus(&view.list_focus, cx);
            }
            Self::Assignment => {
                projects
                    .links
                    .assign(projects.opened.clone().unwrap(), &projects.choices[ix]);
                projects.assigning = None;
                window.focus(&projects.assign_focus, cx);
                projects.filter(view);
            }
            Self::Sessions => {
                let (harness, index) = projects.rows[ix];
                let s = &library(view.all_browsers(), harness)[index];
                projects.opened = Some(list::identity(harness, s));
                view.page = Page::Harness(harness);
                let browser = view.browser(harness);
                browser.select(index, false);
                browser.open_timeline();
                window.focus(&view.detail_focus, cx);
            }
        }
        view.projects = Some(projects);
        if self == Self::Assignment {
            view.sync_links(true, cx);
        }
        view.selection_changed(cx);
    }

    fn render(self, view: &AgentReplay, count: usize, cx: &Context<AgentReplay>) -> Div {
        let p = Palette::current(cx);
        let projects = view.projects.as_ref().unwrap();
        let (id, label, focus, pos) = match self {
            Self::Roots => (
                "project-roots",
                "Projets disponibles",
                &view.list_focus,
                &projects.roots,
            ),
            Self::Sessions => (
                "project-sessions",
                "Sessions par activité",
                &view.detail_focus,
                &projects.sessions,
            ),
            Self::Assignment => (
                "project-options",
                "Rattacher la session",
                &view.list_focus,
                projects.assigning.as_ref().unwrap(),
            ),
        };
        let focus = focus.clone();
        let cursor = pos.cursor;
        let items = uniform_list(
            format!("{id}-rows"),
            count,
            cx.processor(move |view, range: Range<usize>, window, cx| {
                let projects = view.projects.as_ref().unwrap();
                let focused = focus.is_focused(window);
                range
                    .map(|ix| {
                        let active = ix == cursor;
                        let item = match self {
                            Self::Roots | Self::Assignment => {
                                let project = &projects.choices[ix];
                                let assigning = self == Self::Assignment;
                                let selected = if assigning {
                                    *project == projects.assignment()
                                } else {
                                    *project == projects.filters.selected
                                };
                                project.item(assigning, selected, &projects.worktrees, p)
                            }
                            Self::Sessions => {
                                let (id, label, content) = projects.session_row(view, ix, p);
                                list::Item {
                                    id,
                                    label,
                                    content,
                                    selected: active,
                                }
                            }
                        };
                        let button =
                            item.button(ix, count, cursor, focused, p)
                                .on_click(cx.listener(move |view, _, window, cx| {
                                    self.activate(ix, view, window, cx)
                                }));
                        div().px_2().py_0p5().child(button)
                    })
                    .collect()
            }),
        )
        .track_scroll(&pos.scroll)
        .size_full();
        let focus = if self != Self::Sessions {
            &view.list_focus
        } else {
            &view.detail_focus
        };
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .id(id)
                    .test_support()
                    .role(Role::ListBox)
                    .aria_label(label)
                    .track_focus(focus)
                    .size_full()
                    .on_key_down(cx.listener(move |view, event: &KeyDownEvent, window, cx| {
                        if event.keystroke.modifiers != Default::default() {
                            return;
                        }
                        let key = event.keystroke.key.as_str();
                        if matches!(key, "enter" | "space") {
                            cx.stop_propagation();
                            if !event.is_held {
                                self.activate(cursor, view, window, cx);
                            }
                            return;
                        }
                        let pos = self.position(view.projects.as_mut().unwrap());
                        let Some(next) = list::destination(key, &pos.scroll, cursor, count) else {
                            return;
                        };
                        cx.stop_propagation();
                        pos.cursor = next;
                        pos.scroll.scroll_to_item(next, ScrollStrategy::Nearest);
                        cx.notify();
                    }))
                    .child(items),
            )
            .vertical_scrollbar(&pos.scroll)
    }
}
