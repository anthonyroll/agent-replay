use gpui::{Context, Div, FontWeight, Role, div, prelude::*, px, rgb};

use super::{
    AgentReplay, CacheAction, Page, brand, heading, row, sessions::Browser, theme::Palette,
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
                let statuses = [&self.copilot, &self.codex].map(|browser| {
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
                    "Lecture locale uniquement · Horaires en UTC"
                }
            }
        }
    }

    pub(super) fn home(&self, cx: &Context<Self>) -> Div {
        let p = self.appearance.palette();
        let busy = self.codex.loading || self.copilot.loading;
        let refresh = if busy {
            p.note("Actualisation…")
        } else if self.cache_action.busy() {
            div()
        } else {
            div().child(p.button("reload-all", "Actualiser", cx, Self::reload))
        };
        let content = div()
            .max_w(px(980.))
            .w_full()
            .mx_auto()
            .px(px(40.))
            .py(px(42.))
            .child(
                row()
                    .justify_between()
                    .mb(px(26.))
                    .child(
                        div()
                            .text_size(px(24.))
                            .line_height(px(34.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Dernières sessions"),
                    )
                    .child(refresh),
            )
            .child(
                row()
                    .px(px(16.))
                    .pb(px(10.))
                    .gap(px(18.))
                    .child(p.note("Source").w(px(182.)))
                    .child(p.note("Session").flex_1())
                    .child(p.note("Dernière activité").w(px(190.))),
            )
            .child(recent(Harness::Copilot, &self.copilot, p, cx))
            .child(recent(Harness::Codex, &self.codex, p, cx))
            .child(
                row()
                    .justify_between()
                    .border_t_1()
                    .border_color(rgb(p.line))
                    .pt(px(18.))
                    .child(p.note(self.cache_notice()))
                    .when(!self.cache_action.busy(), |r| {
                        r.child(p.button("clear-cache", "Vider le cache", cx, Self::clear_cache))
                    }),
            );
        div().flex_1().min_h(px(0.)).child(
            div()
                .id("home")
                .size_full()
                .overflow_y_scroll()
                .child(content),
        )
    }
}

fn recent(harness: Harness, browser: &Browser, p: Palette, cx: &Context<AgentReplay>) -> Div {
    let library = browser.library.as_ref();
    let latest = library.and_then(|lib| lib.sessions.get(lib.latest_index()?));
    let warning = library.and_then(|lib| lib.warnings.first());
    let source = latest.map_or("Lecture locale", Session::source);
    let brand = row()
        .gap(px(14.))
        .w(px(182.))
        .flex_shrink_0()
        .child(brand(harness, 28., p.text))
        .child(
            div()
                .child(heading(harness.label()))
                .child(p.note(source).mt(px(3.))),
        );
    let mut line = row().gap(px(18.)).px(px(15.)).h(px(100.)).child(brand);
    if let Some(session) = latest {
        let summary = if let Some(change) = session.changes.last() {
            change.label.clone()
        } else {
            format!("Session {}", short_id(session))
        };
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
        let (date, time) = date_time(session);
        line = line
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .child(
                        row()
                            .gap(px(10.))
                            .child(heading(summary).min_w(px(0.)).truncate())
                            .when(!session.changes.is_empty(), |r| {
                                r.child(p.note(short_id(session)).flex_shrink_0())
                            }),
                    )
                    .child(p.note(details).mt(px(3.)).truncate()),
            )
            .child(div().w(px(154.)).child(date).child(p.note(time).mt(px(3.))))
            .child(p.note("›").w(px(18.)).text_size(px(22.)));
    } else {
        let state = if browser.loading {
            "Lecture des journaux…"
        } else if warning.is_some() {
            "Import incomplet"
        } else if library.is_some_and(|lib| !lib.sessions.is_empty()) {
            "Dernière session indéterminée"
        } else {
            "Aucune session disponible"
        };
        line = line
            .child(p.note(state).flex_1())
            .child(p.note("›").w(px(18.)).text_size(px(22.)));
    }
    let interactive = line
        .id(("recent", harness as usize))
        .role(Role::Button)
        .aria_label(format!(
            "Ouvrir {} · {}",
            harness.label(),
            latest.map_or_else(|| "Sessions".into(), short_id)
        ))
        .tab_index(0)
        .cursor_pointer()
        .border_1()
        .border_color(gpui::transparent_black())
        .hover(|s| s.bg(rgb(p.hover)))
        .active(|s| s.bg(rgb(p.selected)))
        .focus_visible(|s| s.border_color(rgb(p.focus)))
        .on_click(cx.listener(move |v, _, _, cx| {
            v.page = Page::Harness(harness);
            v.settings = false;
            v.browser(harness).open_latest();
            cx.notify();
        }));
    div()
        .border_t_1()
        .border_color(rgb(p.line))
        .child(interactive)
        .when_some(warning, |row, message| {
            row.child(p.note(message.clone()).px(px(16.)).pb(px(12.)))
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

pub(super) fn date_time(session: &Session) -> (String, String) {
    const MONTHS: [&str; 12] = [
        "janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.",
        "déc.",
    ];
    let stamp = session.activity_at();
    if let (Some(year), Some(month), Some(day), Some(hour)) = (
        stamp.get(0..4),
        stamp.get(5..7),
        stamp.get(8..10),
        stamp.get(11..16),
    ) && let Ok(m) = month.parse::<usize>()
        && (1..=12).contains(&m)
    {
        (
            format!("{} {} {year}", day.trim_start_matches('0'), MONTHS[m - 1]),
            hour.to_owned(),
        )
    } else {
        ("Date inconnue".into(), String::new())
    }
}
