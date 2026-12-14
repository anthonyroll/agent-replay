mod overview;

use super::{
    AgentReplay, Browser, Harness, Palette, Session, agent_label, date_time, heading, row, short_id,
};
use crate::imports::{Origin, stats::Metric};
use gpui::{Context, Div, FontWeight, Pixels, Role, div, prelude::*, px, rgb};

const LABELS: [&str; 10] = [
    "Durée observée",
    "Tours",
    "Tokens en entrée",
    "Tokens en sortie",
    "Appels d’outils",
    "Erreurs",
    "Compactages",
    "Fichiers modifiés",
    "Lignes ajoutées",
    "Lignes supprimées",
];

#[derive(Clone, PartialEq, Eq)]
struct Key {
    harness: Harness,
    origin: Origin,
    id: String,
    parent: Option<String>,
}

#[derive(Default)]
pub(super) struct Comparison {
    pub(super) scroll: gpui::ScrollHandle,
    choosing: bool,
    periods: bool,
    selected: Vec<Key>,
    offset: usize,
}

#[derive(Clone, Copy)]
struct Column<'a> {
    harness: Harness,
    session: &'a Session,
}

impl Column<'_> {
    fn key(self) -> Key {
        Key {
            harness: self.harness,
            origin: self.session.origin,
            id: self.session.id.clone(),
            parent: self.session.parent_id.clone(),
        }
    }

    fn matches(self, key: &Key) -> bool {
        self.harness == key.harness
            && self.session.origin == key.origin
            && self.session.id == key.id
            && self.session.parent_id == key.parent
    }

    fn origin(self) -> String {
        match self.session.origin {
            Origin::Copilot => format!("Copilot CLI · {}", self.session.source()),
            Origin::Agent => format!("{} · {}", self.harness.label(), agent_label(self.session)),
            _ => self.session.source().into(),
        }
    }

    fn scope(self) -> String {
        if self.session.origin == Origin::Agent {
            "Sous-agent seul".into()
        } else if self.session.agents.is_empty() {
            "Fil principal".into()
        } else {
            match self.session.agents.len() {
                1 => "Sans le sous-agent".into(),
                n => format!("Sans les {n} sous-agents"),
            }
        }
    }
}

fn columns(browser: &Browser) -> impl Iterator<Item = Column<'_>> {
    browser
        .library
        .iter()
        .flat_map(|library| &library.sessions)
        .flat_map(|root| std::iter::once(root).chain(&root.agents))
        .map(|session| Column {
            harness: browser.harness,
            session,
        })
}

pub(super) fn reconcile(first: &mut Browser, second: &mut Browser) {
    let mut a = std::mem::take(&mut first.comparison);
    let mut b = std::mem::take(&mut second.comparison);
    for comparison in [&mut a, &mut b] {
        comparison.selected.retain(|key| {
            columns(first)
                .chain(columns(second))
                .any(|col| col.matches(key))
        });
        comparison.offset = comparison
            .offset
            .min(comparison.selected.len().saturating_sub(1));
    }
    first.comparison = a;
    second.comparison = b;
}

impl Comparison {
    pub(super) fn on_key(&mut self, key: &str) -> bool {
        let mut offset = self.scroll.offset();
        let page = self.scroll.bounds().size.height - px(36.);
        match key {
            "escape" if self.choosing => self.show_picker(false),
            "escape" if !self.selected.is_empty() => *self = Self::default(),
            "escape" if self.periods => self.periods = false,
            "pageup" | "pagedown" => {
                offset.y += if key == "pageup" { page } else { -page };
                self.scroll.set_offset(offset);
            }
            _ => return false,
        }
        true
    }

    fn show_picker(&mut self, choosing: bool) {
        self.choosing = choosing;
        self.scroll.set_offset(Default::default());
    }

    fn toggle(&mut self, key: Key) {
        if let Some(i) = self.selected.iter().position(|k| k == &key) {
            self.selected.remove(i);
        } else {
            self.selected.push(key);
        }
        self.offset = 0;
    }

    pub(super) fn render(
        &self,
        browser: &Browser,
        other: &Browser,
        session: &Session,
        width: Pixels,
        cx: &Context<AgentReplay>,
        p: Palette,
    ) -> Div {
        let reference = Column {
            harness: browser.harness,
            session,
        };
        let candidates = || {
            columns(browser)
                .chain(columns(other))
                .filter(|col| !std::ptr::eq(col.session, session))
        };
        if self.choosing {
            return self.picker(reference, candidates(), cx, p);
        }
        if self.selected.is_empty() {
            return overview::render(reference, self.periods, cx, p);
        }
        let count = self.selected.len();
        let per_page = if width < px(750.) { 1 } else { 2 };
        let offset = self.offset.min(count.saturating_sub(per_page));
        let mut visible = vec![reference];
        visible.extend(
            self.selected
                .iter()
                .skip(offset)
                .take(per_page)
                .filter_map(|key| candidates().find(|col| col.matches(key))),
        );
        let heading_text = match count {
            1 => "Comparaison".to_owned(),
            _ if count == per_page => "Comparaison".to_owned(),
            _ if per_page == 1 => format!("Comparaison · {} sur {count}", offset + 1),
            _ => format!(
                "Comparaison · {} à {} sur {count}",
                offset + 1,
                (offset + per_page).min(count)
            ),
        };
        let bar = row()
            .gap(px(8.))
            .mb(px(12.))
            .child(heading(heading_text).flex_1())
            .when(offset > 0, |r| {
                r.child(p.button("compare-prev", "Préc.", cx, |v, _| {
                    let state = &mut v.current_browser().comparison;
                    state.offset = state.offset.saturating_sub(1);
                }))
            })
            .when(offset + per_page < count, |r| {
                r.child(p.button("compare-next", "Suiv.", cx, |v, _| {
                    v.current_browser().comparison.offset += 1;
                }))
            })
            .child(p.button("compare-clear", "Quitter", cx, |v, _| {
                v.current_browser().comparison = Self::default();
            }))
            .child(p.button("compare-open", "Modifier", cx, |v, _| {
                v.current_browser().comparison.show_picker(true);
            }));
        let mut content = div()
            .px(px(20.))
            .child(bar)
            .child(table(&visible, offset, p))
            .child(p.note("— Indisponible     * Total partiel").mt(px(12.)))
            .child(
                p.note(
                    "Écarts par rapport à la référence, pour les mesures complètes et comparables.",
                )
                .mt(px(4.)),
            );
        for col in visible {
            if !col.session.stats.compactions.is_empty() {
                content = content
                    .child(heading(format!("Compactages · {}", short_id(col.session))).mt(px(20.)))
                    .child(p.note(col.origin()).mt(px(4.)))
                    .child(compactions(col, p, false));
            }
        }
        content
    }

    fn picker<'a>(
        &self,
        reference: Column<'_>,
        candidates: impl Iterator<Item = Column<'a>>,
        cx: &Context<AgentReplay>,
        p: Palette,
    ) -> Div {
        let mut options = candidates.peekable();
        div()
            .px(px(20.))
            .child(
                row()
                    .justify_between()
                    .child(heading(format!(
                        "Sessions à comparer ({})",
                        self.selected.len()
                    )))
                    // L’action conserve le focus en passant de Comparer à Terminer puis Modifier.
                    .child(p.button("compare-open", "Terminer", cx, |v, _| {
                        v.current_browser().comparison.show_picker(false)
                    })),
            )
            .child(
                p.note(format!(
                    "Référence · {} · {}",
                    reference.origin(),
                    reference.session.id
                ))
                .mt(px(6.))
                .mb(px(14.)),
            )
            .when(options.peek().is_none(), |d| {
                d.child(p.note("Aucun autre fil disponible dans les bibliothèques chargées."))
            })
            .children(options.enumerate().map(|(index, col)| {
                let selected = self.selected.iter().any(|key| col.matches(key));
                let (date, time) = date_time(col.session);
                let name = format!("{} · {}", col.origin(), col.session.id);
                let detail = format!("{date} {time} · {} · {}", models(col.session), col.scope());
                let key = col.key();
                row()
                    .id(("comparison-option", index))
                    .role(Role::Button)
                    .aria_selected(selected)
                    .aria_label(name.clone())
                    .tab_index(0)
                    .cursor_pointer()
                    .gap(px(10.))
                    .px(px(12.))
                    .py(px(9.))
                    .mb(px(3.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(gpui::transparent_black())
                    .when(selected, |s| s.bg(rgb(p.selected)))
                    .hover(|s| s.bg(rgb(p.hover)))
                    .active(|s| s.bg(rgb(p.selected)))
                    .focus_visible(|s| s.border_color(rgb(p.focus)))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .child(div().child(name).truncate())
                            .child(p.note(detail).truncate()),
                    )
                    .child(p.note(if selected { "Retirer" } else { "Ajouter" }))
                    .on_click(cx.listener(move |v, _, _, cx| {
                        v.current_browser().comparison.toggle(key.clone());
                        cx.notify();
                    }))
            }))
    }
}

fn models(session: &Session) -> String {
    if session.models.is_empty() {
        "—".into()
    } else {
        session
            .models
            .iter()
            .cloned()
            .collect::<Vec<_>>()
            .join(", ")
    }
}

fn table(columns: &[Column<'_>], offset: usize, p: Palette) -> Div {
    let reference = columns[0];
    let measures = columns
        .iter()
        .map(|col| col.session.stats.measures())
        .collect::<Vec<_>>();
    let line = |name| {
        row()
            .py(px(7.))
            .gap(px(10.))
            .border_b_1()
            .border_color(rgb(p.line))
            .child(p.note(name).w(px(138.)).flex_shrink_0())
    };
    let cell = || div().flex_1().min_w(px(0.)).text_right();
    let mut table = div()
        .child(
            line("Session").children(columns.iter().enumerate().map(|(i, col)| {
                cell()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(if i == 0 {
                        "Référence".to_string()
                    } else {
                        format!("Session {}", offset + i)
                    }))
                    .child(p.note(short_id(col.session)))
            })),
        )
        .child(line("Source").children(columns.iter().map(|col| cell().child(col.origin()))))
        .child(line("Périmètre").children(columns.iter().map(|col| cell().child(col.scope()))))
        .child(
            line("Modèles").children(columns.iter().map(|col| cell().child(models(col.session)))),
        );
    for (i, label) in LABELS.iter().enumerate() {
        table = table.child(line(*label).children(columns.iter().enumerate().map(
            |(index, col)| {
                let value = measures[index][i];
                let delta = if index > 0 && comparable(reference, *col, i) {
                    difference(measures[0][i], value, i == 0)
                } else {
                    None
                };
                cell()
                    .child(div().child(format_metric(value, i == 0)))
                    .when_some(delta, |c, text| c.child(p.note(text)))
            },
        )));
    }
    table
}

fn comparable(a: Column<'_>, b: Column<'_>, index: usize) -> bool {
    if (a.session.origin == Origin::Agent) != (b.session.origin == Origin::Agent) {
        return false;
    }
    // Les tours d’assistant, invocations OTel et tours Codex n’ont pas la même unité.
    index != 1 || (a.harness == b.harness && a.session.native == b.session.native)
}

fn amount(n: u64, duration: bool) -> String {
    if !duration {
        return n.to_string();
    }
    if n < 1000 {
        return format!("{n} ms");
    }
    let seconds = n / 1000;
    let millis = n % 1000;
    if seconds >= 60 && millis == 0 {
        return format!("{} min {:02} s", seconds / 60, seconds % 60);
    }
    if millis == 0 {
        return format!("{seconds} s");
    }
    format!("{seconds},{millis:03} s")
}

fn format_metric(metric: Metric, duration: bool) -> String {
    let Some(value) = metric.value else {
        return "—".into();
    };
    let mut text = amount(value, duration);
    if metric.partial {
        text.push_str(" *");
    }
    text
}

fn difference(base: Metric, other: Metric, duration: bool) -> Option<String> {
    if base.partial || other.partial {
        return None;
    }
    let (a, b) = (base.value?, other.value?);
    if a == b {
        return Some("Identique".into());
    }
    let sign = if b < a { "−" } else { "+" };
    let diff = a.abs_diff(b);
    let mut text = format!("{sign}{}", amount(diff, duration));
    if a != 0 {
        let percent = format!("{:.1}", diff as f64 * 100. / a as f64).replace('.', ",");
        text.push_str(&format!(" · {sign}{percent} %"));
    }
    Some(text)
}

fn compactions(col: Column<'_>, p: Palette, periods: bool) -> Div {
    div().children(
        col.session
            .stats
            .compactions
            .iter()
            .enumerate()
            .map(|(i, event)| {
                let time = event
                    .timestamp
                    .as_deref()
                    .map(|s| format!(" · {} {} UTC", &s[..10], &s[11..19]))
                    .unwrap_or_default();
                div()
                    .mt(px(10.))
                    .child(format!("{} · Événement {}{time}", i + 1, event.position))
                    .child(p.note(format!(
                        "{} · {}",
                        event.model.as_deref().unwrap_or("Modèle inconnu"),
                        event.status
                    )))
                    .child(overview::impact(event, periods, p))
            }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::imports::Sources;

    fn metric(value: u64) -> Metric {
        Metric {
            value: Some(value),
            partial: false,
        }
    }

    #[test]
    fn differences_require_two_complete_values_and_a_nonzero_percentage_base() {
        assert_eq!(
            difference(metric(0), metric(2), false).as_deref(),
            Some("+2")
        );
        assert_eq!(
            difference(metric(10), metric(5), false).as_deref(),
            Some("−5 · −50,0 %")
        );
        assert_eq!(
            difference(metric(0), metric(0), false).as_deref(),
            Some("Identique")
        );
        assert_eq!(difference(metric(10), Metric::default(), false), None);
        assert_eq!(
            difference(
                Metric {
                    partial: true,
                    ..metric(1)
                },
                metric(2),
                false
            ),
            None
        );
        assert_eq!(format_metric(Metric::default(), false), "—");
        assert_eq!(format_metric(metric(0), false), "0");
    }

    #[test]
    fn multiple_selections_survive_reordering_and_drop_removed_threads() {
        let sources = Sources::parse(
            [
                "--codex",
                "tests/fixtures/statistics",
                "--codex",
                "tests/fixtures/codex",
                "--copilot",
                "tests/fixtures/statistics",
            ]
            .into_iter()
            .map(String::from),
        )
        .unwrap();
        let mut a = Browser::new(Harness::Codex, sources.clone());
        let mut b = Browser::new(Harness::Copilot, sources.clone());
        a.replace_library(sources.clone().load(Harness::Codex));
        b.replace_library(sources.clone().load(Harness::Copilot));
        a.section = 2;
        let mut candidates = columns(&a);
        let reference = candidates.next().unwrap();
        let child = candidates.next().unwrap();
        let other = columns(&b).next().unwrap();
        assert!(!comparable(reference, child, 2));
        assert!(!comparable(reference, other, 1));
        assert!(comparable(reference, other, 2));
        let values = reference.session.stats.measures();
        let child_key = child.key();
        drop(candidates);
        a.comparison.toggle(child_key);
        a.comparison.toggle(other.key());
        let mut fresh = sources.load(Harness::Codex);
        fresh.sessions.reverse();
        a.replace_library(fresh);
        reconcile(&mut a, &mut b);
        assert_eq!(a.comparison.selected.len(), 2);
        assert_eq!(a.section, 2);
        assert_eq!(
            a.library.as_ref().unwrap().sessions[a.session]
                .stats
                .measures(),
            values
        );
        b.replace_library(Default::default());
        reconcile(&mut a, &mut b);
        assert_eq!(a.comparison.selected.len(), 1);
        let remaining = a.comparison.selected[0].clone();
        a.comparison.toggle(remaining);
        assert!(a.comparison.selected.is_empty());
    }

    #[test]
    fn escape_returns_to_the_same_individual_view() {
        let session = Session::default();
        let key = Column {
            session: &session,
            harness: Harness::Codex,
        }
        .key();
        let mut state = Comparison::default();
        state.show_picker(true);
        assert!(state.selected.is_empty());
        state.toggle(key);
        assert!(state.on_key("escape"));
        assert!(!state.choosing);
        assert_eq!(state.selected.len(), 1);
        assert!(state.on_key("escape"));
        assert!(state.selected.is_empty());
        assert!(!state.on_key("escape"));
    }
}
