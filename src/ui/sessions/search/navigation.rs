use super::super::{Browser, DiffState, Session};
use super::{AgentReplay, Page, Target, names};
use crate::ui::{review, row};
use gpui_kit::{
    Context, Div, FocusHandle, Window,
    component::{Sizable, button::Button},
    div,
    prelude::*,
    rems,
};

// Le navigateur d’origine garde ses filtres, ses poignées de défilement et sa timeline.
// La consultation emprunte seulement la bibliothèque et la liste des fils.
pub(in crate::ui) struct Visit {
    page: Page,
    previous: FocusHandle,
    back: FocusHandle,
    browser: Browser,
    target: Target,
    agent: Option<usize>,
    panel: Option<review::Panel>,
    rule: Option<usize>,
    color_picker: Option<&'static str>,
}

impl AgentReplay {
    pub(super) fn open_hit(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(search) = &self.search else { return };
        let Some(hit) = search.run.hits.get(ix) else {
            return;
        };
        let (harness, session, agent, target) = (hit.harness, hit.session, hit.agent, hit.target);
        let previous = search.previous.clone();
        self.search = None;
        self.visit_target((harness, session, agent), target, previous, window, cx);
    }

    pub(in crate::ui::sessions) fn open_proof(
        &mut self,
        thread: (super::Harness, usize, Option<usize>),
        location: super::Location,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let previous = window.focused(cx).unwrap_or_else(|| self.workspace.clone());
        self.visit_target(
            thread,
            Target::Event("Observation", location),
            previous,
            window,
            cx,
        );
    }

    fn visit_target(
        &mut self,
        (harness, session, agent): (super::Harness, usize, Option<usize>),
        target: Target,
        previous: FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut next = Browser::new(harness);
        let b = self.browser(harness);
        next.library = b.library.take();
        next.threads = std::mem::take(&mut b.threads);
        next.request_id = b.request_id;
        next.select(session, true);
        if agent.is_some() {
            next.open_agents();
            next.open_thread(next.tree.position(agent));
        }
        let mut rule = None;
        match target {
            Target::Change(i) => {
                next.open_changes();
                next.change = i;
            }
            Target::Rule(i) => {
                next.open_changes();
                next.change = b.change;
                next.reviewing = true;
                rule = self.review.select_rule(i);
            }
            Target::Skill(_) | Target::Mcp(_) => next.timeline.show_inventory(),
            _ => {}
        }
        let browser = std::mem::replace(self.browser(harness), next);
        let panel = (rule.is_none() && self.review.selected_rule().is_some())
            .then(|| std::mem::replace(&mut self.review, review::Panel::new(window, cx)));
        self.visit = Some(Box::new(Visit {
            page: self.page,
            previous,
            back: cx.focus_handle().tab_stop(true),
            browser,
            target,
            agent,
            panel,
            rule,
            color_picker: self.color_picker.take(),
        }));
        self.page = Page::Harness(harness);
        if let Target::Event(_, location) = target {
            self.current_browser().timeline.sought = Some(location);
        }
        self.selection_changed(cx);
        if matches!(
            target,
            Target::Session | Target::Agent | Target::Project | Target::Event(..)
        ) {
            window.focus(&self.detail_focus, cx);
        } else {
            window.focus(&self.visit.as_ref().unwrap().back, cx);
        }
    }

    pub(in crate::ui::sessions) fn inventory_match(&self, thread: &Session) -> Option<String> {
        let visit = self.visit.as_ref()?;
        if self.browsers().0.agent != visit.agent {
            return None;
        }
        let (inventory, i) = match visit.target {
            Target::Skill(i) => (&thread.skills, i),
            Target::Mcp(i) => (&thread.mcp, i),
            _ => return None,
        };
        let name = names(inventory).nth(i)?;
        Some(format!("{} · {name}", visit.target.label()))
    }

    pub(in crate::ui) fn return_from_hit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(visit) = self.visit.take() else {
            return;
        };
        let mut saved = visit.browser;
        let b = self.browser(saved.harness);
        saved.library = b.library.take();
        saved.threads = std::mem::take(&mut b.threads);
        saved.request_id = b.request_id;
        if matches!(saved.diff, DiffState::Loading) {
            saved.displayed = None;
        }
        saved.timeline.resume();
        *b = saved;
        if let Some(panel) = visit.panel {
            self.review = panel;
        } else if let Some(ix) = visit.rule {
            self.review.select_rule(ix);
        }
        self.color_picker = visit.color_picker;
        self.page = visit.page;
        window.focus(&visit.previous, cx);
        self.selection_changed(cx);
    }

    pub(in crate::ui) fn visit_header(&self, cx: &Context<Self>) -> Div {
        let b = self.browsers().0;
        let session = &b.library.as_ref().unwrap().sessions[b.session];
        let thread = b.agent.map_or(session, |i| &session.agents[i]);
        let visit = self.visit.as_ref().unwrap();
        let detail = match visit.target {
            Target::Project if visit.agent == b.agent => self.search_project(b.harness, thread),
            Target::Change(_) if b.section == 1 => {
                thread.changes.get(b.change).map(|c| c.label.as_str())
            }
            _ => None,
        };
        let mut label = format!("{} · {}", b.harness.label(), thread.id);
        if let Some(detail) = detail {
            label.push_str(&format!(" · {} · {detail}", visit.target.label()));
        }
        row()
            .h(rems(3.5))
            .flex_shrink_0()
            .px_3()
            .gap_3()
            .child(
                Button::new("search-back")
                    .small()
                    .outline()
                    .label("← Retour")
                    .track_focus(&visit.back)
                    .on_click(cx.listener(|v, _, window, cx| v.return_from_hit(window, cx))),
            )
            .child(div().flex_1().truncate().child(label))
    }
}
