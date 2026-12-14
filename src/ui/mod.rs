mod diff;
mod home;
#[cfg(test)]
pub(crate) mod measurement;
mod sessions;
mod theme;

use gpui::{Context, Div, FontWeight, Role, SharedString, Window, div, prelude::*, px, rgb, svg};

use crate::imports::{Harness, Sources};
use crate::model::{CheckStatus, Compliance, Replay, Review, Transmission};
use sessions::Browser;
use theme::{Appearance, CODE, MODES, Palette, SCHEMES};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Home,
    Harness(Harness),
    Demos,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CacheAction {
    Idle,
    Waiting,
    Clearing,
    Cleared,
    Failed,
}

impl CacheAction {
    fn busy(self) -> bool {
        matches!(self, Self::Waiting | Self::Clearing)
    }
}

pub struct AgentReplay {
    replay: Replay,
    demo: usize,
    snapshot: usize,
    page: Page,
    sources: Sources,
    cache_action: CacheAction,
    copilot: Browser,
    codex: Browser,
    appearance: Appearance,
    settings: bool,
    save_failed: bool,
}

impl AgentReplay {
    pub fn new(sources: Sources, cx: &mut Context<Self>) -> Self {
        let page = sources.initial().map_or(Page::Home, Page::Harness);
        let mut view = Self {
            replay: Replay::synthetic(),
            demo: 0,
            snapshot: 0,
            page,
            sources,
            cache_action: CacheAction::Idle,
            copilot: Browser::new(Harness::Copilot),
            codex: Browser::new(Harness::Codex),
            appearance: Appearance::load(),
            settings: false,
            save_failed: false,
        };
        #[cfg(test)]
        if measurement::active() {
            view.page = Page::Home;
        }
        view.reload(cx);
        view
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        #[cfg(test)]
        measurement::importing();
        for harness in Harness::ALL {
            self.reload_library(harness, cx);
        }
    }

    fn reload_library(&mut self, harness: Harness, cx: &mut Context<Self>) {
        if !self.cache_action.busy() {
            self.cache_action = CacheAction::Idle;
            let sources = self.sources.clone();
            self.browser(harness).load(sources, cx);
        }
    }

    fn clear_cache(&mut self, cx: &mut Context<Self>) {
        if !self.cache_action.busy() {
            self.cache_action = CacheAction::Waiting;
            self.clear_when_idle(cx);
        }
    }

    fn clear_when_idle(&mut self, cx: &mut Context<Self>) {
        // Attendre aussi les imports planifiés qui n’ont pas encore démarré.
        if self.cache_action != CacheAction::Waiting || self.copilot.loading || self.codex.loading {
            return;
        }
        self.cache_action = CacheAction::Clearing;
        let sources = self.sources.clone();
        let task = cx.background_spawn(async move { sources.clear_cache() });
        cx.spawn(async move |view, cx| {
            let result = task.await;
            let _ = view.update(cx, |view, cx| {
                view.cache_action = if result.is_ok() {
                    CacheAction::Cleared
                } else {
                    CacheAction::Failed
                };
                cx.notify();
            });
        })
        .detach();
    }

    fn browser(&mut self, harness: Harness) -> &mut Browser {
        match harness {
            Harness::Copilot => &mut self.copilot,
            Harness::Codex => &mut self.codex,
        }
    }

    fn current_browser(&mut self) -> &mut Browser {
        let Page::Harness(harness) = self.page else {
            unreachable!("Sélection hors session")
        };
        self.browser(harness)
    }

    fn header(&self, cx: &Context<Self>) -> Div {
        let p = self.appearance.palette();
        let pages = [
            (Page::Home, "Accueil"),
            (Page::Harness(Harness::Copilot), "Copilot CLI"),
            (Page::Harness(Harness::Codex), "Codex"),
            (Page::Demos, "Démos"),
        ];
        row()
            .h(px(62.))
            .flex_shrink_0()
            .px(px(20.))
            .gap(px(18.))
            .bg(rgb(p.panel))
            .border_b_1()
            .border_color(rgb(p.line))
            .child(
                div()
                    .text_size(px(17.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("AgentReplay"),
            )
            .child(div().w(px(1.)).h(px(20.)).bg(rgb(p.line)))
            .child(
                row()
                    .gap(px(4.))
                    .tab_group()
                    .children(pages.into_iter().enumerate().map(|(i, (page, label))| {
                        let active = self.page == page;
                        let fg = if active { p.text } else { p.muted };
                        let item = row()
                            .id(("page", i))
                            .role(Role::Tab)
                            .aria_label(label)
                            .aria_selected(active)
                            .tab_index(i as isize)
                            .gap(px(8.))
                            .cursor_pointer()
                            .px(px(12.))
                            .h(px(38.))
                            .text_color(rgb(fg))
                            .rounded(px(6.))
                            .border_1()
                            .border_color(gpui::transparent_black())
                            .when(active, |s| {
                                s.bg(rgb(p.selected)).font_weight(FontWeight::SEMIBOLD)
                            })
                            .when(!active, |s| {
                                s.hover(|s| s.bg(rgb(p.hover)).text_color(rgb(p.text)))
                            })
                            .active(|s| s.bg(rgb(p.selected)))
                            .focus_visible(|s| s.border_color(rgb(p.focus)))
                            .on_click(cx.listener(move |view, _, _, cx| {
                                view.page = page;
                                view.settings = false;
                                cx.notify();
                            }));
                        let item = match page {
                            Page::Harness(harness) => item.child(brand(harness, 19., fg)),
                            _ => item,
                        };
                        item.child(label)
                    })),
            )
            .child(div().flex_1())
            .child(
                row()
                    .id("appearance")
                    .role(Role::Button)
                    .aria_label("Apparence")
                    .aria_expanded(self.settings)
                    .tab_index(0)
                    .cursor_pointer()
                    .gap(px(8.))
                    .px(px(10.))
                    .h(px(38.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(rgb(p.line))
                    .when(self.settings, |s| s.bg(rgb(p.selected)))
                    .hover(|s| s.bg(rgb(p.hover)))
                    .active(|s| s.bg(rgb(p.selected)))
                    .focus_visible(|s| s.border_color(rgb(p.focus)))
                    .child(
                        svg()
                            .data(include_bytes!("../../assets/icons/settings.svg"))
                            .size(px(16.))
                            .text_color(rgb(p.text)),
                    )
                    .child("Apparence")
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.settings = !view.settings;
                        cx.notify();
                    })),
            )
    }

    fn options(&self, cx: &Context<Self>) -> Div {
        let p = self.appearance.palette();
        row()
            .flex_shrink_0()
            .px(px(24.))
            .py(px(10.))
            .gap(px(12.))
            .border_b_1()
            .border_color(rgb(p.line))
            .child(p.note("Interface"))
            .child(p.tabs(
                "interface",
                MODES.into_iter(),
                self.appearance.interface,
                cx,
                |v, i, _| {
                    v.appearance.interface = i;
                    v.save_failed = v.appearance.save().is_err();
                },
            ))
            .child(div().w(px(1.)).h(px(20.)).mx(px(4.)).bg(rgb(p.line)))
            .child(p.note("Code"))
            .child(p.tabs(
                "code",
                SCHEMES.into_iter(),
                self.appearance.code,
                cx,
                |v, i, _| {
                    v.appearance.code = i;
                    v.save_failed = v.appearance.save().is_err();
                },
            ))
            .child(div().flex_1())
            .child(p.button("close", "Fermer", cx, |v, _| v.settings = false))
    }

    fn demos(&self, cx: &Context<Self>, width: gpui::Pixels) -> Div {
        let panel = px(if width < px(980.) { 274. } else { 310. });
        let p = self.appearance.palette();
        let demo = &self.replay.demos()[self.demo];
        let review = self.replay.review(demo.snapshots[self.snapshot].id);
        div()
            .flex_1()
            .min_h(px(0.))
            .flex()
            .flex_col()
            .child(
                row()
                    .flex_shrink_0()
                    .px(px(20.))
                    .h(px(58.))
                    .gap(px(12.))
                    .child(p.tabs(
                        "demo",
                        self.replay.demos().iter().map(|d| d.label),
                        self.demo,
                        cx,
                        |v, i, _| {
                            v.demo = i;
                            v.snapshot = 0;
                        },
                    ))
                    .child(
                        p.note("Données synthétiques · Contrôles simulés")
                            .flex_1()
                            .truncate(),
                    )
                    .child(p.tabs(
                        "snapshot",
                        demo.snapshots.iter().map(|s| s.id),
                        self.snapshot,
                        cx,
                        |v, i, _| v.snapshot = i,
                    )),
            )
            .child(
                row()
                    .flex_shrink_0()
                    .px(px(24.))
                    .pb(px(18.))
                    .pt(px(6.))
                    .gap(px(18.))
                    .child(p.note(review.rule_source))
                    .child(div().flex_1().text_size(px(15.)).child(review.rule_text)),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h(px(0.))
                    .border_t_1()
                    .border_color(rgb(p.line))
                    .child(diff::viewer(
                        review.snapshot_id,
                        review.diff,
                        CODE[self.appearance.code],
                        width - panel,
                    ))
                    .child(
                        div()
                            .id("evaluation")
                            .overflow_y_scroll()
                            .flex_shrink_0()
                            .w(panel)
                            .border_l_1()
                            .border_color(rgb(p.line))
                            .child(evaluation(&review, p)),
                    ),
            )
    }
}

impl Render for AgentReplay {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        for harness in Harness::ALL {
            let visible = self.page == Page::Harness(harness);
            self.browser(harness).sync_diff(visible, cx);
        }
        #[cfg(test)]
        measurement::on_render(self, window, cx);
        let p = self.appearance.palette();
        let width = window.viewport_size().width;
        let root = div()
            .id("workspace")
            .size_full()
            .flex()
            .flex_col()
            .font_family("Inter")
            .text_size(px(14.))
            .line_height(px(21.))
            .text_color(rgb(p.text))
            .bg(rgb(p.bg))
            .on_key_down(cx.listener(|view, event: &gpui::KeyDownEvent, window, cx| {
                match event.keystroke.key.as_str() {
                    "tab" if event.keystroke.modifiers.shift => window.focus_prev(cx),
                    "tab" => window.focus_next(cx),
                    "escape" if view.settings => {
                        view.settings = false;
                        cx.notify();
                    }
                    key if !view.settings
                        && matches!(view.page, Page::Harness(_))
                        && view.current_browser().statistics_key(key) =>
                    {
                        cx.notify()
                    }
                    _ => {}
                }
            }))
            .child(self.header(cx))
            .when(self.settings, |s| s.child(self.options(cx)))
            .when(self.settings && self.save_failed, |s| {
                s.child(
                    p.note(
                        "Échec de l’enregistrement. Les choix restent actifs dans cette fenêtre.",
                    )
                    .px(px(24.)),
                )
            });
        let code = CODE[self.appearance.code];
        root.child(match self.page {
            Page::Home => self.home(cx),
            Page::Demos => self.demos(cx, width),
            Page::Harness(harness) => {
                let (current, other) = match harness {
                    Harness::Copilot => (&self.copilot, &self.codex),
                    Harness::Codex => (&self.codex, &self.copilot),
                };
                current.render(other, cx, p, code, width, self.cache_action.busy())
            }
        })
    }
}

fn brand(harness: Harness, size: f32, color: u32) -> impl IntoElement {
    let bytes: &[u8] = match harness {
        Harness::Copilot => include_bytes!("../../assets/icons/copilot.svg"),
        Harness::Codex => include_bytes!("../../assets/icons/codex.svg"),
    };
    svg()
        .data(bytes)
        .size(px(size))
        .flex_shrink_0()
        .text_color(rgb(color))
}

fn row() -> Div {
    div().flex().items_center()
}
fn heading(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(15.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.into())
}

impl Palette {
    fn note(self, text: impl Into<SharedString>) -> Div {
        div()
            .text_color(rgb(self.muted))
            .text_size(px(13.))
            .line_height(px(20.))
            .child(text.into())
    }

    fn button(
        self,
        id: &'static str,
        text: &'static str,
        cx: &Context<AgentReplay>,
        action: fn(&mut AgentReplay, &mut Context<AgentReplay>),
    ) -> impl IntoElement + use<> {
        div()
            .id(id)
            .role(Role::Button)
            .aria_label(text)
            .tab_index(0)
            .cursor_pointer()
            .border_1()
            .border_color(rgb(self.line))
            .rounded(px(6.))
            .px(px(11.))
            .py(px(6.))
            .hover(|s| s.bg(rgb(self.hover)))
            .active(|s| s.bg(rgb(self.selected)))
            .focus_visible(|s| s.border_color(rgb(self.focus)))
            .text_size(px(13.))
            .child(text)
            .on_click(cx.listener(move |v, _, _, cx| {
                action(v, cx);
                cx.notify();
            }))
    }

    fn tabs(
        self,
        name: &'static str,
        choices: impl Iterator<Item = impl Into<SharedString>>,
        selected: usize,
        cx: &Context<AgentReplay>,
        select: fn(&mut AgentReplay, usize, &mut Context<AgentReplay>),
    ) -> Div {
        row()
            .tab_group()
            .gap(px(4.))
            .children(choices.enumerate().map(|(index, label)| {
                let active = index == selected;
                let label: SharedString = label.into();
                div()
                    .id((name, index))
                    .role(Role::Tab)
                    .aria_label(label.clone())
                    .aria_selected(active)
                    .tab_index(index as isize)
                    .cursor_pointer()
                    .rounded(px(6.))
                    .px(px(11.))
                    .py(px(6.))
                    .border_1()
                    .border_color(gpui::transparent_black())
                    .text_color(rgb(if active { self.text } else { self.muted }))
                    .when(active, |s| {
                        s.bg(rgb(self.selected)).font_weight(FontWeight::SEMIBOLD)
                    })
                    .when(!active, |s| {
                        s.hover(|s| s.bg(rgb(self.hover)).text_color(rgb(self.text)))
                    })
                    .active(|s| s.bg(rgb(self.selected)))
                    .focus_visible(|s| s.border_color(rgb(self.focus)))
                    .child(label)
                    .on_click(cx.listener(move |view, _, _, cx| {
                        if !active {
                            select(view, index, cx);
                            cx.notify();
                        }
                    }))
            }))
    }
}

fn evaluation(review: &Review, p: Palette) -> Div {
    let (transmission, evidence) = match review.transmission {
        Transmission::Sent => (
            "Transmise",
            "La consigne figure dans le contexte transmis au modèle.",
        ),
        Transmission::Unknown => (
            "Inconnue",
            "Les données disponibles ne permettent pas de confirmer l’envoi de la consigne.",
        ),
    };
    let compliance = match review.compliance {
        Compliance::Compliant => "Conforme",
        Compliance::Violation => "Violation",
    };
    let current = review.current.map(check_label).unwrap_or("Aucun");
    div()
        .px(px(20.))
        .pb(px(24.))
        .child(
            row()
                .h(px(60.))
                .child(heading(format!("Évaluation de {}", review.snapshot_id))),
        )
        .child(fact(p, "Transmission", transmission, evidence))
        .child(fact(
            p,
            "Conformité du diff",
            compliance,
            review.justification,
        ))
        .child(
            row()
                .justify_between()
                .py(px(14.))
                .child("Contrôle simulé")
                .child(heading(current)),
        )
        .child(
            div()
                .border_t_1()
                .border_color(rgb(p.line))
                .pt(px(14.))
                .child("Historique des contrôles")
                .when(review.history.is_empty(), |history| {
                    history.child(p.note("Aucun contrôle antérieur.").mt(px(8.)))
                })
                .children(review.history.iter().map(|item| {
                    row()
                        .justify_between()
                        .mt(px(8.))
                        .child(p.note(item.snapshot_id))
                        .child(p.note(check_label(item.status)))
                })),
        )
}

fn fact(p: Palette, label: &'static str, value: &'static str, detail: &'static str) -> Div {
    div()
        .py(px(14.))
        .border_b_1()
        .border_color(rgb(p.line))
        .child(row().justify_between().child(label).child(heading(value)))
        .child(p.note(detail).mt(px(8.)))
}

fn check_label(status: CheckStatus) -> &'static str {
    match status {
        CheckStatus::Passed => "Réussi",
        CheckStatus::Skipped => "Sauté",
        CheckStatus::Failed => "Échoué",
    }
}
