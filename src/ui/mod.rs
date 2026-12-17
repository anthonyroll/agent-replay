mod diff;
mod home;
#[cfg(test)]
pub(crate) mod measurement;
mod reader;
mod review;
mod sessions;
mod theme;
mod time;

use gpui_kit::component::{
    Selectable, Sizable,
    button::Button,
    h_flex,
    radio::{Radio, RadioGroup},
    tab::{Tab, TabBar},
    window_paddings,
};
use gpui_kit::{
    App, Context, Div, FocusHandle, FontWeight, Hsla, KeyBinding, Pixels, SharedString, Window,
    div, prelude::*, rems, svg,
};

use crate::imports::{Harness, Sources};
use crate::model::{CheckStatus, Compliance, Replay, Review, Transmission};
use sessions::{
    Browser,
    projects::Projects,
    search::{Search, Visit},
};
use theme::{Appearance, CODE, MODES, Palette, SCHEMES};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Home,
    Projects,
    Optimization,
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

gpui_kit::actions!(agent_replay, [Refresh, Dismiss, FindSession]);

pub(super) fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-r", Refresh, Some("AgentReplay")),
        KeyBinding::new("ctrl-k", FindSession, Some("AgentReplay")),
        KeyBinding::new("escape", Dismiss, Some("AgentReplay")),
    ]);
}

pub(super) struct AgentReplay {
    workspace: FocusHandle,
    _focus_lost: gpui_kit::Subscription,
    appearance_focus: FocusHandle,
    list_focus: FocusHandle,
    detail_focus: FocusHandle,
    comparison_focus: FocusHandle,
    changes: sessions::Changes,
    back_focus: FocusHandle,
    saving: bool,
    demo_patches: std::collections::BTreeMap<&'static str, diff::Patch>,
    replay: Replay,
    review: review::Panel,
    demo: usize,
    snapshot: usize,
    page: Page,
    search: Option<Search>,
    visit: Option<Box<Visit>>,
    projects: Option<Projects>,
    sources: Sources,
    time_zone: jiff::tz::TimeZone,
    cache_action: CacheAction,
    copilot: Browser,
    codex: Browser,
    claude: Browser,
    antigravity: Browser,
    appearance: Appearance,
    preferences: Option<std::path::PathBuf>,
    indicators: theme::Indicators,
    color_picker: Option<&'static str>,
    rtk: bool,
    settings: bool,
    save_failed: bool,
}

impl AgentReplay {
    pub(super) fn new(sources: Sources, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let path = theme::path();
        let (appearance, indicators) = Appearance::load(path.as_deref());
        let mut view = Self::workspace(sources, appearance, window, cx);
        view.preferences = path;
        view.indicators = indicators;
        #[cfg(test)]
        if measurement::active() {
            view.page = Page::Home;
        }
        view.reload(cx);
        view
    }

    fn workspace(
        sources: Sources,
        appearance: Appearance,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        appearance.apply(cx);
        let workspace = cx.focus_handle();
        window.focus(&workspace, cx);
        let replay = Replay::synthetic();
        let demo_patches = replay
            .demos()
            .iter()
            .flat_map(|demo| &demo.snapshots)
            .map(|snapshot| {
                (
                    snapshot.id,
                    diff::Patch::parse(replay.review(snapshot.id).diff),
                )
            })
            .collect();
        let page = sources.initial().map_or(Page::Home, Page::Harness);
        Self {
            _focus_lost: cx.on_focus_lost(window, |view, window, cx| {
                let target = window
                    .focus_lost_restore_target(cx)
                    .unwrap_or_else(|| view.workspace.clone());
                window.focus(&target, cx);
            }),
            workspace,
            appearance_focus: cx.focus_handle().tab_stop(true),
            list_focus: cx.focus_handle().tab_stop(true),
            detail_focus: cx.focus_handle().tab_stop(true),
            back_focus: cx.focus_handle().tab_stop(true),
            comparison_focus: cx.focus_handle().tab_stop(true),
            changes: sessions::Changes::default(),
            saving: false,
            replay,
            review: review::Panel::new(window, cx),
            demo_patches,
            demo: 0,
            snapshot: 0,
            page,
            search: None,
            visit: None,
            projects: None,
            sources,
            time_zone: jiff::tz::TimeZone::system(),
            cache_action: CacheAction::Idle,
            copilot: Browser::new(Harness::Copilot).with_search(window, cx),
            codex: Browser::new(Harness::Codex).with_search(window, cx),
            claude: Browser::new(Harness::Claude).with_search(window, cx),
            antigravity: Browser::new(Harness::Antigravity).with_search(window, cx),
            appearance,
            preferences: None,
            indicators: Default::default(),
            color_picker: None,
            rtk: false,
            settings: false,
            save_failed: false,
        }
    }

    fn refresh(&mut self, _: &Refresh, window: &mut Window, cx: &mut Context<Self>) {
        if self.cache_action.busy() {
            return;
        }
        self.return_from_hit(window, cx);
        if self.search.is_some() {
            if !self.loading() {
                self.reload(cx);
                self.search_metadata(cx);
            }
            return;
        }
        match self.page {
            Page::Home | Page::Projects | Page::Optimization if !self.loading() => self.reload(cx),
            Page::Harness(harness) if !self.browsers().0.loading => {
                self.reload_library(harness, cx)
            }
            _ => return,
        }
        self.selection_changed(cx);
    }

    fn dismiss(&mut self, _: &Dismiss, window: &mut Window, cx: &mut Context<Self>) {
        if self.search.is_some() {
            self.close_search(window, cx);
        } else if self.visit.is_some() {
            self.return_from_hit(window, cx);
        } else if self.settings {
            self.close_settings(window, cx);
        } else if self.color_picker.take().is_some() || self.cancel_assignment(window, cx) {
            cx.notify();
        } else if matches!(self.page, Page::Harness(_)) && self.current_browser().dismiss_timeline()
        {
            self.focus_timeline(window, cx);
            self.selection_changed(cx);
        } else if matches!(self.page, Page::Harness(_))
            && self.current_browser().statistics_key("escape")
        {
            window.focus(&self.comparison_focus, cx);
            cx.notify();
        } else if self.in_project() {
            self.project_back(window, cx);
        } else {
            cx.propagate();
        }
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        #[cfg(test)]
        measurement::importing();
        self.refresh_changes(cx);
        for harness in Harness::ALL {
            self.load_library(harness, cx);
        }
    }

    fn reload_library(&mut self, harness: Harness, cx: &mut Context<Self>) {
        self.refresh_changes(cx);
        self.load_library(harness, cx);
    }

    fn load_library(&mut self, harness: Harness, cx: &mut Context<Self>) {
        if !self.cache_action.busy() {
            if let Some(projects) = &mut self.projects {
                projects.invalidate_optimization();
            }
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
        if self.cache_action != CacheAction::Waiting || self.loading() {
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
            Harness::Claude => &mut self.claude,
            Harness::Antigravity => &mut self.antigravity,
        }
    }

    fn all_browsers(&self) -> [&Browser; 4] {
        [&self.copilot, &self.codex, &self.claude, &self.antigravity]
    }

    fn all_browsers_mut(&mut self) -> [&mut Browser; 4] {
        [
            &mut self.copilot,
            &mut self.codex,
            &mut self.claude,
            &mut self.antigravity,
        ]
    }

    fn loading(&self) -> bool {
        self.all_browsers().iter().any(|b| b.loading)
    }

    fn browsers(&self) -> (&Browser, [&Browser; 3]) {
        let Page::Harness(harness) = self.page else {
            unreachable!("Bibliothèques hors session")
        };
        Self::browsers_for(self.all_browsers(), harness)
    }

    fn browsers_for(mut browsers: [&Browser; 4], harness: Harness) -> (&Browser, [&Browser; 3]) {
        let current = browsers.iter().position(|b| b.harness == harness).unwrap();
        browsers[..=current].rotate_right(1);
        let [selected, a, b, c] = browsers;
        (selected, [a, b, c])
    }

    fn current_browser(&mut self) -> &mut Browser {
        let Page::Harness(harness) = self.page else {
            unreachable!("Sélection hors session")
        };
        self.browser(harness)
    }

    fn header(&self, compact: bool, cx: &Context<Self>) -> Div {
        let p = Palette::current(cx);
        let pages = [
            ("home", Page::Home, "Accueil"),
            (
                "copilot",
                Page::Harness(Harness::Copilot),
                Harness::Copilot.label(),
            ),
            (
                "codex",
                Page::Harness(Harness::Codex),
                Harness::Codex.label(),
            ),
            (
                "claude",
                Page::Harness(Harness::Claude),
                Harness::Claude.label(),
            ),
            (
                "antigravity",
                Page::Harness(Harness::Antigravity),
                Harness::Antigravity.label(),
            ),
            ("projects", Page::Projects, "Projets"),
            ("optimization", Page::Optimization, "Optimisation"),
            ("demos", Page::Demos, "Démos"),
        ];
        let navigation = gpui_kit::base::Tabs::new("pages")
            .flex()
            .items_center()
            .when(!compact, |tabs| tabs.gap_1())
            .flex_1()
            .min_w_0()
            .children(pages.map(|(id, page, label)| {
                let active = if self.in_project() {
                    page == Page::Projects
                } else {
                    self.page == page
                };
                let fg = if active { p.text } else { p.tab_text };
                let tab = gpui_kit::base::Tab::new(id)
                    .accessibility_label(label)
                    .selected(active)
                    .gap_1()
                    .px_2()
                    .when(compact, |tab| tab.px(rems(0.125)).text_size(rems(0.8125)))
                    .flex_shrink_0()
                    .h_8()
                    .rounded_md()
                    .text_color(fg)
                    .border_1()
                    .border_color(gpui_kit::transparent_black())
                    .when(active, |tab| {
                        tab.bg(p.selected).font_weight(FontWeight::SEMIBOLD)
                    })
                    .when(!active, |tab| {
                        tab.hover(|s| s.bg(p.hover).text_color(p.text))
                    })
                    .active(|s| s.bg(p.selected))
                    .focus_visible(|s| s.border_color(p.focus))
                    .on_click(cx.listener(move |view, _, window, cx| {
                        if let Some(projects) = &mut view.projects {
                            projects.leave_session();
                        }
                        view.page = page;
                        if matches!(page, Page::Projects | Page::Optimization) {
                            view.open_projects(window, cx);
                        }
                        view.settings = false;
                        view.selection_changed(cx);
                    }));
                match page {
                    Page::Harness(harness)
                        if Self::browsers_for(self.all_browsers(), harness)
                            .0
                            .library
                            .as_ref()
                            .is_none_or(|lib| lib.installed.is_none()) =>
                    {
                        tab.child(brand(harness, 1.125, fg))
                    }
                    Page::Harness(harness) => tab.child(brand(harness, 1.125, p.text)).child(label),
                    _ => tab.child(label),
                }
            }));
        row()
            .h(rems(3.5))
            .flex_shrink_0()
            .px_3()
            .gap_2()
            .bg(p.panel)
            .border_b_1()
            .border_color(p.line)
            .when(!compact, |bar| {
                bar.child(
                    div()
                        .text_lg()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("AgentReplay"),
                )
            })
            .child(navigation)
            .child(
                Button::new("appearance")
                    .outline()
                    .track_focus(&self.appearance_focus)
                    .selected(self.settings)
                    .when(self.settings, |button| {
                        button.bg(p.selected).text_color(p.text)
                    })
                    .focus_visible(|s| s.border_color(p.focus))
                    .aria_expanded(self.settings)
                    .label("Apparence")
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.settings = !view.settings;
                        cx.notify();
                    })),
            )
    }

    fn close_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.settings = false;
        window.focus(&self.appearance_focus, cx);
        cx.notify();
    }

    fn options(&self, cx: &Context<Self>) -> Div {
        let p = Palette::current(cx);
        let option = |(id, label): (&'static str, &'static str)| {
            Radio::new(id).label(label).hover(|s| s.bg(p.hover))
        };
        row()
            .flex_shrink_0()
            .px_5()
            .py_3()
            .gap_4()
            .flex_wrap()
            .border_b_1()
            .border_color(p.line)
            .child(p.note("Interface").text_color(p.tab_text))
            .child(
                RadioGroup::horizontal("interface")
                    .children(
                        [("interface-dark", MODES[0]), ("interface-light", MODES[1])].map(option),
                    )
                    .selected_index(Some(self.appearance.interface))
                    .on_change(cx.listener(|view, ix: &usize, _, cx| {
                        if view.appearance.interface != *ix {
                            view.appearance.interface = *ix;
                            view.appearance.apply(cx);
                            view.save_appearance(cx);
                        }
                    })),
            )
            .child(p.note("Code").text_color(p.tab_text).ml_2())
            .child(
                RadioGroup::horizontal("code")
                    .children(
                        [
                            ("code-dark", SCHEMES[0]),
                            ("code-light", SCHEMES[1]),
                            ("code-midnight", SCHEMES[2]),
                        ]
                        .map(option),
                    )
                    .selected_index(Some(self.appearance.code))
                    .on_change(cx.listener(|view, ix: &usize, _, cx| {
                        if view.appearance.code != *ix {
                            view.appearance.code = *ix;
                            view.save_appearance(cx);
                        }
                    })),
            )
            .child(
                Button::new("close")
                    .small()
                    .label("Fermer")
                    .ml_auto()
                    .on_click(cx.listener(|view, _, window, cx| view.close_settings(window, cx))),
            )
    }

    // Une seule écriture à la fois, y compris si plusieurs choix se succèdent rapidement.
    fn save_appearance(&mut self, cx: &mut Context<Self>) {
        self.save_failed = false;
        cx.notify();
        if self.saving {
            return;
        }
        let Some(path) = self.preferences.clone() else {
            self.save_failed = true;
            return;
        };
        self.saving = true;
        let appearance = self.appearance;
        let indicators = self.indicators.clone();
        let save = cx.background_spawn({
            let indicators = indicators.clone();
            async move { appearance.save(&path, &indicators) }
        });
        cx.spawn(async move |view, cx| {
            let failed = save.await.is_err();
            let _ = view.update(cx, |view, cx| {
                view.saving = false;
                if view.appearance != appearance || view.indicators != indicators {
                    view.save_appearance(cx);
                } else if failed {
                    view.save_failed = true;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn selection_changed(&mut self, cx: &mut Context<Self>) {
        let target = match self.page {
            Page::Harness(_) => self.browsers().0.review_target(),
            _ => None,
        };
        self.review.track(target);
        for harness in Harness::ALL {
            let visible = self.page == Page::Harness(harness);
            self.browser(harness).sync_diff(visible, cx);
        }
        cx.notify();
    }

    fn demos(&self, cx: &Context<Self>, width: Pixels, rem: Pixels) -> Div {
        let panel = rem * if width < rem * 61. { 17. } else { 19.5 };
        let p = Palette::current(cx);
        let demo = &self.replay.demos()[self.demo];
        let review = self.replay.review(demo.snapshots[self.snapshot].id);
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(
                row()
                    .flex_shrink_0()
                    .px_5()
                    .h(rems(3.5))
                    .gap_3()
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
                    .px_6()
                    .pb_4()
                    .pt_1p5()
                    .gap_4()
                    .child(p.note(review.rule_source))
                    .child(
                        div()
                            .flex_1()
                            .text_size(rems(0.9375))
                            .child(review.rule_text),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .border_t_1()
                    .border_color(p.line)
                    .child(diff::viewer(
                        review.snapshot_id,
                        &self.demo_patches[review.snapshot_id],
                        CODE[self.appearance.code],
                        width - panel,
                        rem,
                    ))
                    .child(
                        div()
                            .flex_shrink_0()
                            .w(panel)
                            .border_l_1()
                            .border_color(p.line)
                            .child(reader::document(
                                review.snapshot_id,
                                "Évaluation",
                                evaluation(&review, p),
                            )),
                    ),
            )
    }
}

impl Render for AgentReplay {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        measurement::on_render(self, window, cx);
        let p = Palette::current(cx);
        let frame = window_paddings(window);
        let width = window.viewport_size().width - frame.left - frame.right;
        let root = div()
            .id("workspace")
            .size_full()
            .flex()
            .flex_col()
            .font_family("Inter")
            .text_sm()
            .line_height(rems(1.3125))
            .text_color(p.text)
            .bg(p.bg)
            .track_focus(&self.workspace)
            .key_context("AgentReplay")
            .on_action(cx.listener(Self::find_session))
            .on_action(cx.listener(Self::refresh))
            .on_action(cx.listener(Self::dismiss))
            .on_key_down(cx.listener(|view, event: &gpui_kit::KeyDownEvent, _, cx| {
                let key = event.keystroke.key.as_str();
                if view.search.is_none()
                    && !view.settings
                    && matches!(view.page, Page::Harness(_))
                    && matches!(key, "pageup" | "pagedown")
                    && view.current_browser().statistics_key(key)
                {
                    cx.notify();
                }
            }));
        if let Some(search) = &self.search {
            return root.child(search.render(self, cx));
        }
        if self.visit.is_some() {
            return root
                .child(self.visit_header(cx))
                .child(self.browsers().0.render(self, cx, window, width));
        }
        let root = root
            .child(self.header(width < window.rem_size() * 65., cx))
            .when(self.settings, |s| s.child(self.options(cx)))
            .when(self.settings && self.save_failed, |s| {
                s.child(
                    p.note(
                        "Échec de l’enregistrement. Les choix restent actifs dans cette fenêtre.",
                    )
                    .px_6(),
                )
            });

        root.child(match self.page {
            Page::Home => self.home(cx),
            Page::Projects | Page::Optimization => self.projects.as_ref().unwrap().render(self, cx),
            Page::Demos => self.demos(cx, width, window.rem_size()),
            Page::Harness(_) => self.browsers().0.render(self, cx, window, width),
        })
    }
}

fn brand(harness: Harness, size: f32, color: Hsla) -> impl IntoElement {
    let bytes: &[u8] = match harness {
        Harness::Copilot => include_bytes!("../../assets/icons/copilot.svg"),
        Harness::Codex => include_bytes!("../../assets/icons/codex.svg"),
        Harness::Claude => include_bytes!("../../assets/icons/claude.svg"),
        Harness::Antigravity => include_bytes!("../../assets/icons/antigravity.svg"),
    };
    svg()
        .data(bytes)
        .size(rems(size))
        .flex_shrink_0()
        .text_color(color)
}

fn row() -> Div {
    h_flex()
}
fn heading(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(rems(0.9375))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.into())
}

impl Palette {
    fn status(self, id: &'static str, text: impl Into<SharedString>) -> impl IntoElement {
        use gpui_kit::TestSupportExt;
        let text = text.into();
        self.note(text.clone())
            .id(id)
            .test_support()
            .role(gpui_kit::Role::Status)
            .aria_label(text)
    }

    fn note(self, text: impl Into<SharedString>) -> Div {
        div()
            .text_color(self.muted)
            .text_size(rems(0.8125))
            .line_height(rems(1.25))
            .child(text.into())
    }

    fn button(
        self,
        id: &'static str,
        text: &'static str,
        cx: &Context<AgentReplay>,
        action: impl Fn(&mut AgentReplay, &mut Context<AgentReplay>) + 'static,
    ) -> Button {
        Button::new(id)
            .outline()
            .small()
            .label(text)
            .on_click(cx.listener(move |view, _, _, cx| {
                action(view, cx);
                view.selection_changed(cx);
            }))
    }

    fn tabs(
        self,
        name: &'static str,
        choices: impl Iterator<Item = impl Into<SharedString>>,
        selected: usize,
        cx: &Context<AgentReplay>,
        select: fn(&mut AgentReplay, usize, &mut Context<AgentReplay>),
    ) -> TabBar {
        TabBar::new(name)
            .segmented()
            .small()
            .children(choices.enumerate().map(|(ix, label)| {
                Tab::new()
                    .label(label)
                    .when(name == "section", |tab| tab.flex_1())
                    .when(selected == ix, |tab| tab.font_weight(FontWeight::SEMIBOLD))
            }))
            .selected_index(selected)
            .on_click(cx.listener(move |view, ix: &usize, _, cx| {
                if *ix != selected {
                    select(view, *ix, cx);
                    view.selection_changed(cx);
                }
            }))
    }
}

fn evaluation(review: &Review, p: Palette) -> Div {
    use gpui_kit::TestSupportExt;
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
        .px_5()
        .pb_6()
        .child(
            row()
                .h(rems(3.75))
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
                .py_4()
                .child("Contrôle simulé")
                .child(
                    heading(current)
                        .id("demo-result")
                        .test_support()
                        .role(gpui_kit::Role::Status)
                        .aria_label(current),
                ),
        )
        .child(
            div()
                .border_t_1()
                .border_color(p.line)
                .pt_4()
                .child("Historique des contrôles")
                .when(review.history.is_empty(), |history| {
                    history.child(p.note("Aucun contrôle antérieur.").mt_2())
                })
                .when(!review.history.is_empty(), |history| {
                    let entries = review
                        .history
                        .iter()
                        .map(|item| format!("{} · {}", item.snapshot_id, check_label(item.status)))
                        .collect::<Vec<_>>()
                        .join("\n");
                    history.child(div().mt_2().child(p.status("demo-history", entries)))
                }),
        )
}

fn fact(p: Palette, label: &'static str, value: &'static str, detail: &'static str) -> Div {
    div()
        .py_4()
        .border_b_1()
        .border_color(p.line)
        .child(row().justify_between().child(label).child(heading(value)))
        .child(p.note(detail).mt_2())
}

fn check_label(status: CheckStatus) -> &'static str {
    match status {
        CheckStatus::Passed => "Réussi",
        CheckStatus::Skipped => "Sauté",
        CheckStatus::Failed => "Échoué",
    }
}
