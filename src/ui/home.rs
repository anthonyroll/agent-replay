use gpui_kit::{
    Context, Div, FontWeight, TestSupportExt,
    component::{Disableable, Sizable, scroll::ScrollableElement},
    div,
    prelude::*,
    rems,
};

use super::{
    AgentReplay, CacheAction, Page, brand, heading, row, sessions::Browser, theme::Palette, time,
};
use crate::imports::{CacheStatus, Harness, Session};

impl AgentReplay {
    fn cache_notice(&self) -> &'static str {
        match self.cache_action {
            CacheAction::Waiting => "Vidage en attente de la fin de l’actualisation…",
            CacheAction::Clearing => "Vidage du cache…",
            CacheAction::Cleared => "Cache vidé. Les sessions restent ouvertes.",
            CacheAction::Failed => "Échec du vidage. Des données peuvent rester dans le cache.",
            CacheAction::Idle => {
                let statuses = self.all_browsers().map(|browser| {
                    browser
                        .library
                        .as_ref()
                        .map(|lib| lib.cache)
                        .unwrap_or_default()
                });
                if statuses.contains(&CacheStatus::Unavailable) {
                    "Cache indisponible. Lecture directe des journaux concernés."
                } else if statuses.contains(&CacheStatus::RebuiltDamaged) {
                    "Index endommagé. Cache reconstruit depuis les journaux."
                } else if statuses.contains(&CacheStatus::RebuiltIncompatible) {
                    "Format d’index incompatible. Cache reconstruit depuis les journaux."
                } else {
                    "Lecture locale uniquement"
                }
            }
        }
    }

    pub(super) fn home(&self, cx: &Context<Self>) -> Div {
        let p = Palette::current(cx);
        let busy = self.loading();
        let refresh = p
            .button("reload-all", "Actualiser", cx, Self::reload)
            .tooltip("Actualiser les quatre bibliothèques (Ctrl+R)")
            .loading(busy)
            .disabled(busy || self.cache_action.busy());
        let content = div()
            .max_w(rems(61.25))
            .w_full()
            .mx_auto()
            .px_5()
            .py_4()
            .child(
                row()
                    .justify_between()
                    .mb_3()
                    .child(
                        div()
                            .text_2xl()
                            .line_height(rems(2.125))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Dernières sessions"),
                    )
                    .child(
                        row()
                            .gap_2()
                            .child(
                                gpui_kit::component::button::Button::new("find-session")
                                    .small()
                                    .outline()
                                    .label("Rechercher · Ctrl+K")
                                    .on_click(cx.listener(|v, _, window, cx| {
                                        v.find_session(&super::FindSession, window, cx)
                                    })),
                            )
                            .child(refresh),
                    ),
            )
            .when(self.all_browsers().iter().any(|b| {
                b.library.as_ref().is_some_and(|lib| lib.windows_unavailable)
            }), |content| {
                content.child(p.status(
                    "windows-unavailable",
                    "Profil Windows indéterminé ou inaccessible. Indique les sources au lancement ou réessaie avec Actualiser.",
                ))
            })
            .child(
                row()
                    .border_x_1()
                    .border_color(gpui_kit::transparent_black())
                    .px_3()
                    .pb_2p5()
                    .gap_3()
                    .child(p.note("Source").w(rems(14.)))
                    .child(p.note("Session").flex_1())
                    .child(p.note("Dernière activité").w(rems(12.))),
            )
            .children(
                self.all_browsers()
                    .into_iter()
                    .map(|browser| recent(browser.harness, browser, &self.time_zone, p, cx)),
            )
            .child(
                row()
                    .justify_between()
                    .border_t_1()
                    .border_color(p.line)
                    .pt_4()
                    .child(p.status(
                        "cache-status",
                        format!("{} · {}", self.cache_notice(), time::label(&self.time_zone)),
                    ))
                    .child(
                        p.button("clear-cache", "Vider le cache", cx, Self::clear_cache)
                            .disabled(self.cache_action.busy()),
                    ),
            );
        div().flex_1().min_h_0().child(
            div()
                .size_full()
                .overflow_y_scrollbar()
                .id("home")
                .child(content),
        )
    }
}

fn recent(
    harness: Harness,
    browser: &Browser,
    zone: &jiff::tz::TimeZone,
    p: Palette,
    cx: &Context<AgentReplay>,
) -> Div {
    let library = browser.library.as_ref();
    let latest = library.and_then(|lib| lib.sessions.get(lib.latest_index()?));
    let warning = library.and_then(|lib| lib.warnings.first());
    let installed = library
        .and_then(|lib| lib.installed)
        .map(|system| format!("Installé · {}", system.label()));
    let journals = library
        .and_then(|lib| lib.journals)
        .map(|system| format!("Journaux · {}", system.label()));
    let mut description = format!("Ouvrir {}", harness.label());
    for evidence in [&installed, &journals].into_iter().flatten() {
        description.push_str(" · ");
        description.push_str(evidence);
    }
    let brand = row()
        .gap_3()
        .w(rems(14.))
        .flex_shrink_0()
        .child(brand(harness, 1.75, p.text))
        .child(
            div()
                .child(heading(harness.label()))
                .when_some(installed, |d, text| d.child(p.note(text)))
                .when_some(journals, |d, text| d.child(p.note(text))),
        );
    let mut line = row().gap_3().px_3().min_h(rems(4.5)).child(brand);
    if let Some(session) = latest {
        let summary = super::sessions::list::title(session, zone);
        let source = format!("{} · {}", session.source(), session.systems.label());
        description.push_str(&format!(" · {source} · {summary}"));
        if !session.changes.is_empty() {
            description.push_str(&format!(" · {}", short_id(session)));
        }
        let mut details = session
            .models
            .iter()
            .cloned()
            .collect::<Vec<_>>()
            .join(", ");
        if !details.is_empty() {
            details.push_str("  ·  ");
        }
        details.push_str(&edits(session.changes.len()));
        if !session.agents.is_empty() {
            details.push_str(&format!(
                "  ·  {} sous-agent{}",
                session.agents.len(),
                if session.agents.len() > 1 { "s" } else { "" }
            ));
        }
        let (date, time) = time::activity(session.activity_at(), zone);
        line = line
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        heading(summary)
                            .id("recent-title")
                            .test_support()
                            .text_base()
                            .line_clamp(2),
                    )
                    .child(p.note(source))
                    .child(
                        row()
                            .gap_2p5()
                            .child(p.note(details).min_w_0().truncate())
                            .when(!session.changes.is_empty(), |r| {
                                r.child(p.note(short_id(session)).text_xs().flex_shrink_0())
                            }),
                    ),
            )
            .child(div().w(rems(8.)).child(date).child(p.note(time).mt_1()))
            .child(p.note("›").w(rems(1.)).text_xl());
    } else {
        let state = if browser.loading {
            "Lecture des journaux…"
        } else if warning.is_some() {
            "Import incomplet"
        } else if library.is_some_and(|lib| !lib.sessions.is_empty()) {
            "Dernière session indéterminée"
        } else {
            "Aucune session"
        };
        description.push_str(&format!(" · {state}"));
        line = line
            .child(p.note(state).flex_1())
            .child(p.note("›").w(rems(1.)).text_xl());
    }
    let interactive = gpui_kit::base::Button::new(match harness {
        Harness::Copilot => "recent-copilot",
        Harness::Codex => "recent-codex",
        Harness::Claude => "recent-claude",
        Harness::Antigravity => "recent-antigravity",
    })
    .flex_1()
    .min_w_0()
    .accessibility_label(description)
    .child(line.w_full().line_height(rems(1.375)))
    .border_1()
    .border_color(gpui_kit::transparent_black())
    .hover(|s| s.bg(p.hover))
    .active(|s| s.bg(p.selected))
    .focus_visible(|s| s.border_color(p.focus))
    .on_click(cx.listener(move |v, event, window, cx| {
        v.page = Page::Harness(harness);
        v.settings = false;
        let opened = v.browser(harness).open_latest();
        if v.browser(harness)
            .library
            .as_ref()
            .is_some_and(|lib| !lib.sessions.is_empty())
        {
            window.focus(&v.list_focus, cx);
        } else {
            window.focus(&v.workspace, cx);
        }
        v.selection_changed(cx);
        if opened && matches!(event, gpui_kit::ClickEvent::Mouse(_)) {
            v.review.detect(&v.sources, cx);
        }
    }));
    div()
        .border_t_1()
        .border_color(p.line)
        .child(row().child(interactive).when(latest.is_some(), |bar| {
            let id = match harness {
                Harness::Copilot => "timeline-copilot",
                Harness::Codex => "timeline-codex",
                Harness::Claude => "timeline-claude",
                Harness::Antigravity => "timeline-antigravity",
            };
            bar.child(
                gpui_kit::component::button::Button::new(id)
                    .small()
                    .outline()
                    .label("Timeline")
                    .tooltip(format!("Parcourir la dernière session {}", harness.label()))
                    .on_click(cx.listener(move |view, _, window, cx| {
                        if view.browser(harness).open_latest() {
                            view.page = Page::Harness(harness);
                            view.settings = false;
                            window.focus(&view.detail_focus, cx);
                            view.selection_changed(cx);
                        }
                    })),
            )
        }))
        .when_some(warning, |row, message| {
            row.child(p.note(message.clone()).px_4().pb_3())
        })
}

pub(super) fn short_id(session: &Session) -> String {
    if session.id.len() <= 20 {
        return session.id.clone();
    }
    let suffix = session.id.rsplit('-').next().unwrap_or(&session.id);
    suffix.chars().take(12).collect()
}

pub(super) fn edits(count: usize) -> String {
    match count {
        0 => "Aucune édition".into(),
        1 => "1 édition".into(),
        n => format!("{n} éditions"),
    }
}
