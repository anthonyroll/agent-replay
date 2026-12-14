mod statistics;

use std::collections::BTreeSet;

use gpui::{Context, Div, FontWeight, Role, div, prelude::*, px, rgb};

use super::{
    AgentReplay, diff, heading,
    home::{date_time, edits, short_id},
    row,
    theme::{Code, Palette},
};
use crate::imports::{DiffRequest, Harness, Inventory, Library, Session, Sources};

pub(super) enum DiffState {
    Absent,
    Loading,
    Ready(String),
    Unreadable,
}

pub(super) struct Browser {
    harness: Harness,
    agent: Option<usize>,
    parent_change: usize,
    pub library: Option<Library>,
    sources: Sources,
    pub(super) loading: bool,
    session: usize,
    section: usize,
    change: usize,
    comparison: statistics::Comparison,
    pub(super) diff: DiffState,
    displayed: Option<(usize, Option<usize>, usize)>,
    request_id: u64,
}

impl Browser {
    pub(super) fn statistics_key(&mut self, key: &str) -> bool {
        self.section == 2 && self.comparison.on_key(key)
    }

    pub fn new(harness: Harness, sources: Sources) -> Self {
        Self {
            harness,
            agent: None,
            parent_change: 0,
            library: None,
            sources,
            loading: false,
            session: 0,
            section: 0,
            change: 0,
            comparison: statistics::Comparison::default(),
            diff: DiffState::Absent,
            displayed: None,
            request_id: 0,
        }
    }

    fn request_diff(&mut self, visible: bool) -> Option<(u64, DiffRequest)> {
        let selection = (visible && self.section == 1 && !self.loading).then_some((
            self.session,
            self.agent,
            self.change,
        ));
        if self.displayed == selection {
            return None;
        }
        self.displayed = selection;
        self.request_id += 1;
        self.diff = DiffState::Absent;
        let (session, agent, change) = selection?;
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

    fn receive_diff(&mut self, id: u64, diff: Option<String>) {
        if id == self.request_id && matches!(self.diff, DiffState::Loading) {
            self.diff = diff.map_or(DiffState::Unreadable, DiffState::Ready);
        }
    }

    pub(super) fn sync_diff(&mut self, visible: bool, cx: &mut Context<AgentReplay>) {
        let Some((id, request)) = self.request_diff(visible) else {
            return;
        };
        let harness = self.harness;
        let read = cx.background_spawn(async move { request.read() });
        cx.spawn(async move |view, cx| {
            let result = read.await;
            let _ = view.update(cx, |view, cx| {
                view.browser(harness).receive_diff(id, result);
                cx.notify();
            });
        })
        .detach();
    }

    pub fn load(&mut self, cx: &mut Context<AgentReplay>) {
        let harness = self.harness;
        if self.loading {
            return;
        }
        self.loading = true;
        let sources = self.sources.clone();
        let import = cx.background_spawn(async move { sources.open(harness) });
        cx.spawn(async move |view, cx| {
            let library = import.await;
            let _ = view.update(cx, |view, cx| {
                view.browser(harness).replace_library(library);
                statistics::reconcile(&mut view.copilot, &mut view.codex);
                #[cfg(test)]
                super::measurement::loaded(view);
                cx.notify();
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
            library
                .sessions
                .iter()
                .position(|s| s.id == selected.id && s.origin == selected.origin)
        });
        let root = index.and_then(|i| library.sessions.get(i));
        let old_agent = self.agent.and_then(|i| old?.agents.get(i));
        let agent =
            old_agent.and_then(|previous| root?.agents.iter().position(|a| a.id == previous.id));
        let selected = agent.and_then(|i| root?.agents.get(i)).or(root);
        let restore = |from: Option<&Session>, to: Option<&Session>, index: usize| {
            let previous = from?.changes.get(index)?;
            let next = &to?.changes;
            if next.get(index) == Some(previous) {
                Some(index)
            } else {
                next.iter().position(|change| change == previous)
            }
        };
        self.change = restore(old_agent.or(old), selected, self.change).unwrap_or(0);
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
        self.library = Some(library);
        self.loading = false;
    }

    pub(super) fn open_latest(&mut self) {
        if let Some(lib) = &self.library
            && let Some(index) = lib.latest_index()
        {
            self.select(index, true);
        }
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
        }
        self.session = index;
        self.agent = None;
        self.section = if latest && !session.changes.is_empty() {
            1
        } else if latest || self.section == 3 {
            0
        } else {
            self.section
        };
        self.change = if latest {
            session.changes.len().saturating_sub(1)
        } else {
            0
        };
        self.parent_change = 0;
    }

    pub fn render(
        &self,
        other: &Browser,
        cx: &Context<AgentReplay>,
        p: Palette,
        code: Code,
        width: gpui::Pixels,
    ) -> Div {
        let compact = width < px(980.);
        let panel = px(if compact { 242. } else { 268. });
        let Some(library) = &self.library else {
            return div()
                .p(px(28.))
                .child(p.note(format!("Lecture des sessions {}…", self.harness.label())));
        };
        let sessions = &library.sessions;
        let sidebar = div()
            .w(panel)
            .flex_shrink_0()
            .flex()
            .flex_col()
            .bg(rgb(p.panel))
            .border_r_1()
            .border_color(rgb(p.line))
            .child(
                row()
                    .h(px(60.))
                    .flex_shrink_0()
                    .px(px(15.))
                    .justify_between()
                    .child(heading(format!("Sessions ({})", sessions.len())))
                    .when(self.loading, |r| r.child(p.note("Lecture…")))
                    .when(!self.loading, |r| {
                        r.child(p.button("reload", "Actualiser", cx, |v, cx| {
                            v.current_browser().load(cx)
                        }))
                    }),
            )
            .child(
                div()
                    .id(("session-list", self.harness as usize))
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .px(px(8.))
                    .children(sessions.iter().enumerate().map(|(index, session)| {
                        let active = index == self.session;
                        let (date, time) = date_time(session);
                        let source = if compact {
                            session
                                .source()
                                .replace("Codex · origine inconnue", "Origine inconnue")
                        } else {
                            session.source().to_owned()
                        };
                        div()
                            .id(("session", index))
                            .role(Role::Button)
                            .aria_selected(active)
                            .aria_label(format!(
                                "{source}, {date} {time} UTC, {}",
                                edits(session.changes.len())
                            ))
                            .tab_index(0)
                            .cursor_pointer()
                            .rounded(px(6.))
                            .mb(px(3.))
                            .px(px(12.))
                            .py(px(10.))
                            .border_1()
                            .border_color(gpui::transparent_black())
                            .when(active, |s| s.bg(rgb(p.selected)))
                            .when(!active, |s| s.hover(|style| style.bg(rgb(p.hover))))
                            .active(|s| s.bg(rgb(p.selected)))
                            .focus_visible(|s| s.border_color(rgb(p.focus)))
                            .child(
                                row()
                                    .justify_between()
                                    .child(div().font_weight(FontWeight::SEMIBOLD).child(date))
                                    .child(p.note(time)),
                            )
                            .child(
                                row()
                                    .mt(px(3.))
                                    .gap(px(8.))
                                    .justify_between()
                                    .child(p.note(source).flex_1().truncate())
                                    .when(!session.changes.is_empty(), |r| {
                                        r.child(p.note(edits(session.changes.len())))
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
                                .truncate()
                                .mt(px(2.)),
                            )
                            .on_click(cx.listener(move |v, _, _, cx| {
                                v.current_browser().select(index, false);
                                cx.notify();
                            }))
                    })),
            )
            .child(
                p.note("Heures en UTC")
                    .px(px(18.))
                    .py(px(10.))
                    .flex_shrink_0(),
            );
        let mut detail = div().flex_1().min_w(px(0.)).flex().flex_col();
        if let Some(warning) = library.warnings.first() {
            let count = library.warnings.len();
            let text = if count > 1 {
                format!("{warning} ({count} alertes)")
            } else {
                warning.clone()
            };
            detail = detail.child(p.note(text).px(px(24.)).py(px(8.)));
        }
        if let Some(root) = sessions.get(self.session) {
            let session = self.agent.and_then(|i| root.agents.get(i)).unwrap_or(root);
            if self.agent.is_some() {
                detail = detail.child(
                    row()
                        .gap(px(14.))
                        .pt(px(12.))
                        .px(px(20.))
                        .flex_shrink_0()
                        .child(p.button("agents-back", "← Sous-agents", cx, |view, _| {
                            let b = view.current_browser();
                            b.agent = None;
                            b.section = 3;
                            b.comparison = statistics::Comparison::default();
                            b.change = b.parent_change;
                        }))
                        .child(heading(agent_label(session)).flex_1().truncate()),
                );
            }
            detail = detail.child(
                row()
                    .flex_shrink_0()
                    .h(px(60.))
                    .px(px(16.))
                    .gap(px(14.))
                    .child(
                        p.tabs(
                            "section",
                            ["Contexte", "Modifications", "Statistiques"]
                                .into_iter()
                                .map(gpui::SharedString::from)
                                .chain((!session.agents.is_empty()).then(|| {
                                    gpui::SharedString::from(format!(
                                        "Sous-agents ({})",
                                        session.agents.len()
                                    ))
                                })),
                            self.section,
                            cx,
                            |v, i, _| {
                                let browser = v.current_browser();
                                browser.section = i;
                                browser.comparison = statistics::Comparison::default();
                            },
                        ),
                    )
                    .when(!compact, |bar| {
                        bar.child(p.note(short_id(session)).flex_1().text_right().truncate())
                    }),
            );
            let key = format!(
                "{}-{}-{}-{}",
                self.harness.label(),
                session.id,
                self.section,
                self.change,
            );
            detail = if self.section == 1 {
                detail.child(self.changes(session, cx, p, code, key, width - panel))
            } else {
                detail.child(
                    div()
                        .id(gpui::SharedString::from(key))
                        .flex_1()
                        .min_h(px(0.))
                        .overflow_y_scroll()
                        .when(self.section == 2, |panel| {
                            panel.track_scroll(&self.comparison.scroll)
                        })
                        .pb(px(24.))
                        .child(if self.section == 3 {
                            agents(session, cx, p)
                        } else if self.section == 2 {
                            self.comparison
                                .render(self, other, session, width - panel, cx, p)
                        } else {
                            context(session, p)
                        }),
                )
            };
        } else {
            let hint = match self.harness {
                Harness::Copilot => {
                    "Utilisez --copilot pour un journal ou --otel pour un export JSONL."
                }
                Harness::Codex => {
                    "Utilisez --codex pour un dossier de sessions ou un fichier JSONL."
                }
            };
            detail = detail.child(
                div()
                    .p(px(28.))
                    .child(heading(format!("Aucune session {}", self.harness.label())))
                    .child(p.note(hint).mt(px(8.))),
            );
        }
        div()
            .flex()
            .flex_1()
            .min_h(px(0.))
            .child(sidebar)
            .child(detail)
    }

    fn changes(
        &self,
        session: &Session,
        cx: &Context<AgentReplay>,
        p: Palette,
        code: Code,
        key: String,
        width: gpui::Pixels,
    ) -> Div {
        let Some(change) = session.changes.get(self.change) else {
            return div()
                .px(px(24.))
                .py(px(16.))
                .child(p.note("Aucune modification de fichier consignée pour cette session."));
        };
        let count = session.changes.len();
        let nav = row()
            .px(px(24.))
            .gap(px(10.))
            .pb(px(12.))
            .flex_shrink_0()
            .child(heading(format!("Édition {} sur {count}", self.change + 1)).flex_1())
            .when(self.change > 0, |r| {
                r.child(p.button("prev", "← Précédente", cx, |v, _| {
                    let b = v.current_browser();
                    b.change = b.change.saturating_sub(1);
                }))
            })
            .when(self.change + 1 < count, |r| {
                r.child(p.button("next", "Suivante →", cx, |v, _| {
                    v.current_browser().change += 1
                }))
            });
        let ctx = &change.context;
        let source = if ctx.at_call { "Appel" } else { "Confirmation" };
        let mut details = vec![format!("{source} · Événement {}", ctx.position)];
        if let Some(turn) = ctx.turn {
            details.push(format!("Tour {turn}"));
        }
        if let Some(time) = &ctx.timestamp {
            details.push(format!("{} UTC", &time[11..19]));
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
        let mut body = div()
            .flex_1()
            .min_h(px(0.))
            .flex()
            .flex_col()
            .child(nav)
            .child(
                div()
                    .px(px(24.))
                    .pb(px(8.))
                    .flex_shrink_0()
                    .child(p.note(details.join(" · ")).truncate())
                    .when(!observations.is_empty(), |d| {
                        d.child(p.note(observations.join(" · ")).truncate())
                    }),
            );
        if change.partial && matches!(self.diff, DiffState::Ready(_)) {
            body = body.child(
                p.note("Diff partiel · Certains fichiers n’ont pas de contenu lisible.")
                    .px(px(24.))
                    .pb(px(8.)),
            );
        }
        if let DiffState::Ready(raw) = &self.diff {
            body = body.child(diff::viewer(key, raw, code, width));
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
                    .px(px(24.))
                    .py(px(14.))
                    .border_t_1()
                    .border_color(rgb(p.line))
                    .child(heading(change.label.clone()).truncate())
                    .child(p.note(message).mt(px(6.))),
            );
        }
        body.child(
            p.note("Transmission inconnue · Conformité non évaluée · Aucun contrôle lié au diff")
                .px(px(18.))
                .py(px(10.))
                .border_t_1()
                .border_color(rgb(p.line))
                .flex_shrink_0(),
        )
    }
}

fn agent_label(agent: &Session) -> String {
    agent
        .agent_name
        .clone()
        .unwrap_or_else(|| format!("Agent {}", agent.id.rsplit('-').next().unwrap_or_default()))
}

fn agents(session: &Session, cx: &Context<AgentReplay>, p: Palette) -> Div {
    div()
        .px(px(24.))
        .child(
            row()
                .px(px(12.))
                .py(px(8.))
                .gap(px(12.))
                .child(p.note("Sous-agent").flex_1())
                .child(p.note("Modèle").flex_1())
                .child(p.note("Éditions").w(px(90.))),
        )
        .children(session.agents.iter().enumerate().map(|(index, agent)| {
            let files = agent
                .changes
                .iter()
                .map(|change| change.label.as_str())
                .collect::<BTreeSet<_>>()
                .into_iter()
                .take(4)
                .collect::<Vec<_>>()
                .join(", ");
            let models = if agent.models.is_empty() {
                "Non renseigné".to_owned()
            } else {
                agent.models.iter().cloned().collect::<Vec<_>>().join(", ")
            };
            row()
                .id(("agent", index))
                .role(Role::Button)
                .tab_index(index as isize)
                .px(px(12.))
                .py(px(14.))
                .gap(px(12.))
                .cursor_pointer()
                .border_t_1()
                .border_color(rgb(p.line))
                .hover(|s| s.bg(rgb(p.hover)))
                .active(|s| s.bg(rgb(p.selected)))
                .focus_visible(|s| s.bg(rgb(p.selected)).border_color(rgb(p.focus)))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .child(div().truncate().child(agent_label(agent)))
                        .when(!files.is_empty(), |name| {
                            name.child(p.note(files).mt(px(3.)).truncate())
                        }),
                )
                .child(p.note(models).flex_1().min_w(px(0.)).truncate())
                .child(
                    row()
                        .w(px(90.))
                        .justify_between()
                        .child(agent.changes.len().to_string())
                        .child(p.note("›")),
                )
                .on_click(cx.listener(move |view, _, _, cx| {
                    let browser = view.current_browser();
                    browser.parent_change = browser.change;
                    browser.change = 0;
                    browser.agent = Some(index);
                    browser.comparison = statistics::Comparison::default();
                    browser.section = 0;
                    cx.notify();
                }))
        }))
}

fn context(session: &Session, p: Palette) -> Div {
    div()
        .px(px(24.))
        .child(
            p.note(format!("{}  ·  {}", session.source(), session.id))
                .mb(px(12.)),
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
                .mt(px(20.)),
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
        .mt(px(13.))
        .pt(px(13.))
        .border_t_1()
        .border_color(rgb(p.line))
        .child(heading(title))
        .when(rows.is_empty(), |section| {
            section.child(p.note("Non renseigné").mt(px(6.)))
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
        .mt(px(6.))
        .gap(px(12.))
        .child(p.note(title).w(px(124.)).flex_shrink_0())
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .line_height(px(20.))
                .when(values.is_empty(), |s| s.text_color(rgb(p.muted)))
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
        let mut browser = Browser::new(Harness::Codex, sources.clone());
        browser.replace_library(sources.load(Harness::Codex));
        assert!(browser.request_diff(false).is_none());
        browser.open_latest();
        let (old, pending) = browser.request_diff(true).unwrap();
        assert!(matches!(browser.diff, DiffState::Loading));
        assert!(browser.request_diff(true).is_none());
        browser.select(1, false);
        let (active, current) = browser.request_diff(true).unwrap();
        browser.receive_diff(active, current.read());
        browser.receive_diff(old, pending.read());
        assert!(matches!(&browser.diff, DiffState::Ready(text) if text.contains("+    stock > 0")));
        assert!(browser.request_diff(false).is_none());
        let (reopened, _) = browser.request_diff(true).unwrap();
        browser.receive_diff(active, Some("ancienne édition".into()));
        assert!(matches!(browser.diff, DiffState::Loading));
        browser.receive_diff(reopened, None);
        assert!(matches!(browser.diff, DiffState::Unreadable));
    }

    #[test]
    fn home_opens_latest_parent_and_edit_or_context_without_edits() {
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
        let mut copilot = Browser::new(Harness::Copilot, sources.clone());
        copilot.replace_library(sources.clone().load(Harness::Copilot));
        copilot.select(1, false);
        copilot.open_latest();
        assert_eq!(
            (copilot.session, copilot.section, copilot.change),
            (0, 1, 1)
        );
        assert!(copilot.request_diff(true).is_none());
        assert!(matches!(copilot.diff, DiffState::Absent));
        let mut codex = Browser::new(Harness::Codex, sources.clone());
        codex.replace_library(sources.load(Harness::Codex));
        codex.agent = Some(0);
        codex.open_latest();
        assert_eq!((codex.session, codex.agent, codex.section), (0, None, 1));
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
        let mut browser = Browser::new(Harness::Codex, sources.clone());
        browser.replace_library(load());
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
