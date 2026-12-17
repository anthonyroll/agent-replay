mod content;
mod navigation;
mod render;

pub(super) use crate::imports::activity::Location;
pub(in crate::ui) use navigation::Visit;

use super::{AgentReplay, Harness, Inventory, list};
use crate::ui::{FindSession, Page};
use gpui_kit::{
    Context, Entity, FocusHandle, Focusable, UniformListScrollHandle, Window,
    component::input::{InputEvent, InputState},
    prelude::*,
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

const LIMIT: usize = 200;

#[derive(Clone, Copy, Debug)]
enum Target {
    Session,
    Agent,
    Project,
    Change(usize),
    Skill(usize),
    Mcp(usize),
    Rule(usize),
    Event(&'static str, Location),
}

impl Target {
    fn label(self) -> &'static str {
        match self {
            Self::Session => "Titre",
            Self::Agent => "Sous-agent",
            Self::Project => "Projet",
            Self::Change(_) => "Fichier",
            Self::Skill(_) => "Skill",
            Self::Mcp(_) => "Serveur MCP",
            Self::Rule(_) => "Règle",
            Self::Event(kind, _) => kind,
        }
    }
}

struct Hit {
    harness: Harness,
    session: usize,
    agent: Option<usize>,
    target: Target,
    excerpt: String,
}

pub(in crate::ui) struct Search {
    input: Entity<InputState>,
    previous: FocusHandle,
    scroll: UniformListScrollHandle,
    cursor: usize,
    run: Run,
}

#[derive(Default)]
struct Run {
    query: String,
    cancelled: Arc<AtomicBool>,
    scope: Vec<(Harness, usize)>,
    done: usize,
    hits: Vec<Hit>,
    partial: bool,
    limited: bool,
    content_start: Option<usize>,
    unavailable: usize,
}

impl Drop for Run {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}

impl Run {
    fn stopped(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }

    fn can_read(&self) -> bool {
        !self.running() && !self.stopped() && self.content_start.is_none() && !self.scope.is_empty()
    }

    fn running(&self) -> bool {
        self.done < self.scope.len()
            && !self.stopped()
            && match self.content_start {
                Some(start) => self.hits.len() - start < LIMIT,
                None => !self.limited,
            }
    }

    fn metadata(&mut self, view: &AgentReplay, harness: Harness, index: usize) {
        let b = AgentReplay::browsers_for(view.all_browsers(), harness).0;
        let root = &b.library.as_ref().unwrap().sessions[index];
        for (i, s) in std::iter::once(root).chain(&root.agents).enumerate() {
            let agent = i.checked_sub(1);
            let mut add = |target, text: &str| {
                if self.hits.len() == LIMIT {
                    self.limited = true;
                    return;
                }
                if let Some(excerpt) = excerpt(text, &self.query) {
                    self.hits.push(Hit {
                        harness,
                        session: index,
                        agent,
                        target,
                        excerpt,
                    });
                }
            };
            if agent.is_none() || s.title.is_some() {
                add(Target::Session, &list::title(s, &view.time_zone));
            }
            if let Some(name) = &s.agent_name {
                add(Target::Agent, name);
            }
            if let Some(path) = view.search_project(harness, s) {
                add(Target::Project, path);
            }
            for (ix, change) in s.changes.iter().enumerate() {
                add(Target::Change(ix), &change.label);
            }
            for (ix, name) in names(&s.skills).enumerate() {
                add(Target::Skill(ix), name);
            }
            for (ix, name) in names(&s.mcp).enumerate() {
                add(Target::Mcp(ix), name);
            }
            if view.page == Page::Harness(harness)
                && (b.session, b.agent) == (index, agent)
                && let Some(book) = view.review.searchable()
            {
                for (ix, rule) in book.rules.iter().enumerate() {
                    add(Target::Rule(ix), &rule.text);
                }
            }
            if self.limited {
                break;
            }
        }
    }
}

fn names(inventory: &Inventory) -> impl Iterator<Item = &String> {
    let Inventory {
        available,
        loaded,
        invoked,
    } = inventory;
    available.union(loaded).chain(
        invoked
            .iter()
            .filter(|n| !available.contains(*n) && !loaded.contains(*n)),
    )
}

fn excerpt(text: &str, query: &str) -> Option<String> {
    let folded = list::fold(text);
    let at = folded.find(query)?;
    let skip = folded[..at].chars().count().saturating_sub(36);
    let mut chars = text.chars().skip(skip);
    let mut sample = if skip > 0 {
        "…".into()
    } else {
        String::new()
    };
    sample.extend(
        chars
            .by_ref()
            .take(144)
            .map(|c| if c.is_control() { ' ' } else { c }),
    );
    if chars.next().is_some() {
        sample.push('…');
    }
    Some(sample)
}

impl AgentReplay {
    pub(in crate::ui) fn find_session(
        &mut self,
        _: &FindSession,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(search) = &self.search {
            window.focus(&search.input.focus_handle(cx), cx);
            return;
        }
        self.return_from_hit(window, cx);
        let input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Rechercher dans les sessions"));
        cx.subscribe_in(&input, window, |view, input, event, window, cx| {
            let Some(search) = &view.search else { return };
            if &search.input != input {
                return;
            }
            match event {
                InputEvent::Change => view.search_metadata(cx),
                InputEvent::PressEnter { .. } => view.open_hit(search.cursor, window, cx),
                _ => {}
            }
        })
        .detach();
        let previous = window.focused(cx).unwrap_or_else(|| self.workspace.clone());
        window.focus(&input.focus_handle(cx), cx);
        self.search = Some(Search {
            input,
            previous,
            scroll: UniformListScrollHandle::new(),
            cursor: 0,
            run: Run::default(),
        });
        cx.notify();
    }

    pub(in crate::ui) fn close_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(search) = self.search.take() {
            window.focus(&search.previous, cx);
            cx.notify();
        }
    }

    pub(in crate::ui) fn search_metadata(&mut self, cx: &mut Context<Self>) {
        let Some(mut search) = self.search.take() else {
            return;
        };
        search.cursor = 0;
        search.scroll = UniformListScrollHandle::new();
        search.run = Run::default();
        let run = &mut search.run;
        run.query = list::fold(search.input.read(cx).value().trim());
        if !self.loading() && !run.query.is_empty() {
            for b in self.all_browsers() {
                if let Some(lib) = &b.library {
                    run.partial |= lib.windows_unavailable || !lib.warnings.is_empty();
                    run.scope
                        .extend((0..lib.sessions.len()).map(|i| (b.harness, i)));
                }
            }
        }
        self.search = Some(search);
        self.metadata_batch(cx);
    }

    fn metadata_batch(&mut self, cx: &mut Context<Self>) {
        let Some(mut search) = self.search.take() else {
            return;
        };
        let run = &mut search.run;
        for _ in 0..32 {
            if !run.running() {
                break;
            }
            let (harness, index) = run.scope[run.done];
            run.metadata(self, harness, index);
            run.done += 1;
        }
        if run.running() {
            let token = run.cancelled.clone();
            cx.spawn(async move |view, cx| {
                let _ = view.update(cx, |view, cx| {
                    if !token.load(Ordering::Relaxed) {
                        view.metadata_batch(cx);
                    }
                });
            })
            .detach();
        }
        self.search = Some(search);
        cx.notify();
    }
}
