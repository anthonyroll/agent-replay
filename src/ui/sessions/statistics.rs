mod changes;
pub(in crate::ui) use changes::Changes;
mod overview;
pub(super) use overview::{details, impact};
mod periods;
mod protocol;

use super::{
    AgentReplay, Browser, Harness, Palette, Session, Threads, agent_label, detail, heading, list,
    models, row, short_id, time,
};
use crate::imports::{Library, Origin, stats::Metric};
use gpui_kit::{
    Context, Div, ScrollStrategy,
    component::{Disableable, Sizable, button::Button},
    div,
    prelude::*,
    rems,
};

pub(super) const LABELS: [&str; 10] = [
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
pub(super) struct Key {
    harness: Harness,
    origin: Origin,
    source: String,
    id: String,
    parent: Option<String>,
}

#[derive(Default)]
pub(super) struct Comparison {
    pub(super) scroll: gpui_kit::ScrollHandle,
    pub(super) choosing: bool,
    periods: bool,
    before_after: bool,
    show_protocol: bool,
    protocol: Option<protocol::Panel>,
    selected: Vec<Key>,
    offset: usize,
}

#[derive(Clone, Copy)]
pub(super) struct Column<'a> {
    harness: Harness,
    session: &'a Session,
}

impl Column<'_> {
    pub(super) fn key(self) -> Key {
        Key {
            harness: self.harness,
            origin: self.session.origin,
            source: self.session.source().into(),
            id: self.session.id.clone(),
            parent: self.session.parent_id.clone(),
        }
    }

    fn matches(self, key: &Key) -> bool {
        self.harness == key.harness
            && self.session.origin == key.origin
            && self.session.source() == key.source
            && self.session.id == key.id
            && self.session.parent_id == key.parent
    }

    fn title(self, zone: &jiff::tz::TimeZone) -> String {
        if self.session.origin == Origin::Agent && self.session.title.is_none() {
            agent_label(self.session)
        } else {
            list::title(self.session, zone)
        }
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

// Les sélecteurs peuvent référencer toute bibliothèque qui vient de changer.
pub(super) fn refresh(mut browsers: [&mut Browser; 4], harness: Harness, library: Library) {
    let shared = browsers.each_ref().map(|b| &**b);
    let highlighted = shared.map(|browser| {
        browser
            .comparison
            .choosing
            .then(|| {
                candidate(
                    browser,
                    AgentReplay::browsers_for(shared, browser.harness).1,
                    browser.cursor,
                )
                .map(Column::key)
            })
            .flatten()
    });
    let changed = browsers.iter_mut().find(|b| b.harness == harness).unwrap();
    changed.replace_library(library);
    let mut comparisons = browsers
        .each_mut()
        .map(|b| std::mem::take(&mut b.comparison));
    let shared = browsers.each_ref().map(|b| &**b);
    let changed = *shared.iter().find(|b| b.harness == harness).unwrap();
    for comparison in &mut comparisons {
        comparison
            .selected
            .retain(|key| key.harness != harness || columns(changed).any(|col| col.matches(key)));
        if comparison.protocol.is_some() && comparison.selected.len() != 2 {
            // Ne pas substituer silencieusement les écarts libres à ceux du triplet.
            *comparison = Comparison::default();
            continue;
        }
        comparison.offset = comparison
            .offset
            .min(comparison.selected.len().saturating_sub(1));
    }
    let cursors = std::array::from_fn::<_, 4, _>(|i| {
        let browser = shared[i];
        let (_, others) = AgentReplay::browsers_for(shared, browser.harness);
        let count = candidate_count(browser, others);
        let cursor = highlighted[i]
            .as_ref()
            .and_then(|key| {
                (0..count)
                    .find(|&ix| candidate(browser, others, ix).is_some_and(|col| col.matches(key)))
            })
            .unwrap_or(0);
        (count, cursor)
    });
    for (i, (browser, comparison)) in browsers.into_iter().zip(comparisons).enumerate() {
        browser.comparison = comparison;
        if browser.comparison.choosing {
            let (count, cursor) = cursors[i];
            browser.cursor = cursor;
            if count > 0 {
                browser
                    .detail_scroll
                    .scroll_to_item(cursor, ScrollStrategy::Nearest);
            }
        }
    }
}

pub(super) fn candidate_count(browser: &Browser, others: [&Browser; 3]) -> usize {
    (browser.threads.len() + others.iter().map(|b| b.threads.len()).sum::<usize>())
        .saturating_sub(1)
}

fn picker_button(label: &'static str, view: &AgentReplay, cx: &Context<AgentReplay>) -> Button {
    Button::new("compare-open")
        .outline()
        .small()
        .label(label)
        .track_focus(&view.comparison_focus)
        .on_click(cx.listener(|view, _, window, cx| {
            let (browser, other) = view.browsers();
            let choosing = !browser.comparison.choosing;
            let has_candidates = candidate_count(browser, other) > 0;
            let browser = view.current_browser();
            browser.reset_cursor();
            browser.comparison.show_picker(choosing);
            if choosing && has_candidates {
                window.focus(&view.detail_focus, cx);
            } else {
                window.focus(&view.comparison_focus, cx);
            }
            cx.notify();
        }))
}

impl Comparison {
    pub(super) fn on_key(&mut self, key: &str) -> bool {
        let mut offset = self.scroll.offset();
        let page = self.scroll.bounds().size.height * 0.9;
        match key {
            "escape" if self.before_after => {
                self.before_after = false;
                self.scroll.set_offset(Default::default());
            }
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

    pub(super) fn toggle(&mut self, key: Key) {
        self.protocol = None;
        self.show_protocol = false;
        if let Some(i) = self.selected.iter().position(|k| k == &key) {
            self.selected.remove(i);
        } else {
            self.selected.push(key);
        }
        self.offset = 0;
    }

    pub(super) fn render(
        &self,
        view: &AgentReplay,
        session: &Session,
        width_rem: f32,
        cx: &Context<AgentReplay>,
        p: Palette,
    ) -> Div {
        let (browser, other) = view.browsers();
        let reference = Column {
            harness: browser.harness,
            session,
        };
        let candidates = || {
            columns(browser)
                .chain(other.into_iter().flat_map(columns))
                .filter(|col| !std::ptr::eq(col.session, session))
        };
        if self.before_after {
            return view.changes.render(self, view, cx, p);
        }
        if self.selected.is_empty() {
            return overview::render(view, reference, self.periods, cx, p);
        }
        let count = self.selected.len();
        if self.show_protocol
            && view.indicators.detailed
            && let Some(panel) = &self.protocol
            && let [first, second] = self.selected.as_slice()
            && let Some(one) = candidates().find(|col| col.matches(first))
            && let Some(two) = candidates().find(|col| col.matches(second))
        {
            return panel.render([reference, one, two], view, cx, p);
        }
        let per_page = if width_rem < 47. { 1 } else { 2 };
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
            .gap_2()
            .mb_3()
            .child(heading(heading_text).flex_1())
            .when(count > per_page, |bar| {
                bar.child(
                    p.button("compare-prev", "Préc.", cx, move |v, _| {
                        v.current_browser().comparison.offset = offset.saturating_sub(1);
                    })
                    .disabled(offset == 0),
                )
                .child(
                    p.button("compare-next", "Suiv.", cx, move |v, _| {
                        v.current_browser().comparison.offset = offset + 1;
                    })
                    .disabled(offset + per_page >= count),
                )
            })
            .child(quit_button(cx))
            .child(picker_button("Modifier…", view, cx));
        let mut content = div()
            .px_5()
            .child(bar)
            .child(
                row()
                    .gap_2()
                    .child(p.note("Libre"))
                    .when(count == 2 && view.indicators.detailed, |r| {
                        r.child(protocol::open_button(cx))
                    })
                    .child(changes::open_button(cx)),
            )
            .child(table(&visible, offset, view, p))
            .child(p.note("— Indisponible     * Total partiel").mt_3())
            .child(
                p.note(
                    "Écarts par rapport à la référence, pour les mesures complètes et comparables.",
                )
                .mt_1(),
            );
        for col in visible {
            if !col.session.stats.compactions.is_empty() {
                content = content
                    .child(heading(format!("Compactages · {}", col.title(&view.time_zone))).mt_5())
                    .child(
                        p.note(format!("{} · {}", col.origin(), short_id(col.session)))
                            .mt_1(),
                    )
                    .child(compactions(col, view, p, false));
            }
        }
        content
    }

    pub(super) fn picker(
        &self,
        view: &AgentReplay,
        session: &Session,
        cx: &Context<AgentReplay>,
        p: Palette,
    ) -> Div {
        let (browser, other) = view.browsers();
        let count = candidate_count(browser, other);
        let reference = Column {
            harness: browser.harness,
            session,
        };
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(
                row()
                    .px_5()
                    .gap_2()
                    .child(heading(format!("Libre ({})", self.selected.len())).flex_1())
                    .child(changes::open_button(cx))
                    .child(picker_button("Terminer", view, cx)),
            )
            .child(
                p.note(format!(
                    "Référence · {} · {} · {}",
                    reference.title(&view.time_zone),
                    reference.origin(),
                    session.id
                ))
                .px_5()
                .mt_1()
                .mb_3()
                .truncate(),
            )
            .when(count == 0, |d| {
                d.child(
                    p.note("Aucun autre fil disponible dans les bibliothèques chargées.")
                        .px_5(),
                )
            })
            .when(count > 0, |d| {
                d.child(Threads::Candidates.render(view, count, cx))
            })
    }
}

fn quit_button(cx: &Context<AgentReplay>) -> Button {
    Button::new("compare-clear")
        .outline()
        .small()
        .label("Quitter")
        .on_click(cx.listener(|view, _, window, cx| {
            view.current_browser().comparison = Comparison::default();
            window.focus(&view.comparison_focus, cx);
            cx.notify();
        }))
}

// La référence n'est pas proposée parmi les candidats. L'index aplati permet
// de ne parcourir que les lignes demandées, même en fin de bibliothèque.
pub(super) fn candidate<'a>(
    browser: &'a Browser,
    others: [&'a Browser; 3],
    ix: usize,
) -> Option<Column<'a>> {
    let reference = browser
        .threads
        .binary_search(&(browser.session, browser.agent))
        .ok()?;
    let ix = ix + usize::from(ix >= reference);
    let mut ix = ix;
    let mut owner = browser;
    for next in others {
        if ix < owner.threads.len() {
            break;
        }
        ix -= owner.threads.len();
        owner = next;
    }
    let (session, agent) = *owner.threads.get(ix)?;
    let root = owner.library.as_ref()?.sessions.get(session)?;
    let session = match agent {
        Some(i) => root.agents.get(i)?,
        None => root,
    };
    Some(Column {
        harness: owner.harness,
        session,
    })
}

impl<'a> Column<'a> {
    pub(super) fn presentation(
        self,
        comparison: &Comparison,
        zone: &jiff::tz::TimeZone,
        p: Palette,
    ) -> (Harness, &'a Session, String, Div, bool) {
        let selected = comparison.selected.iter().any(|key| self.matches(key));
        let (date, time) = time::activity(self.session.activity_at(), zone);
        let name = self.title(zone);
        let source = format!("{} · {}", self.origin(), self.session.id);
        let detail = format!(
            "{date} {time} · {} · {}",
            models(self.session),
            self.scope()
        );
        let action = if selected { "Retirer" } else { "Ajouter" };
        let label = format!("{action} · {name} · {source}");
        let content = row()
            .h(rems(4.5))
            .gap_3()
            .px_3()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(heading(name).truncate())
                    .child(p.note(source).truncate())
                    .child(p.note(detail).truncate()),
            )
            .child(p.note(action));
        (self.harness, self.session, label, content, selected)
    }
}

fn table(columns: &[Column<'_>], offset: usize, view: &AgentReplay, p: Palette) -> Div {
    let reference = columns[0];
    let measures = columns
        .iter()
        .map(|col| col.session.stats.measures())
        .collect::<Vec<_>>();
    let line = |name| {
        row()
            .py_2()
            .gap_2p5()
            .border_b_1()
            .border_color(p.line)
            .child(p.note(name).w(rems(8.625)).flex_shrink_0())
    };
    let cell = || div().flex_1().min_w_0().text_right();
    let mut table = div()
        .child(
            line("Session").children(columns.iter().enumerate().map(|(i, col)| {
                let id = list::identity(col.harness, col.session);
                let role = if i == 0 {
                    "Référence".to_string()
                } else {
                    format!("Session {}", offset + i)
                };
                cell()
                    .child(detail::title(
                        format!("comparison-title-{id}"),
                        col.title(&view.time_zone),
                    ))
                    .child(
                        p.note(format!("{role} · {}", short_id(col.session)))
                            .truncate(),
                    )
            })),
        )
        .child(line("Source").children(columns.iter().map(|col| cell().child(col.origin()))))
        .child(line("Périmètre").children(columns.iter().map(|col| cell().child(col.scope()))))
        .child(
            line("Modèles").children(columns.iter().map(|col| cell().child(models(col.session)))),
        );
    for (i, label) in LABELS
        .into_iter()
        .chain([super::measures::CONSUMED])
        .enumerate()
    {
        let value_at = |index: usize| {
            if i == LABELS.len() {
                columns[index].session.stats.consumed_tokens()
            } else {
                measures[index][i]
            }
        };
        let base = value_at(0);
        table = table.child(line(label).children(columns.iter().enumerate().map(
            |(index, col)| {
                let value = value_at(index);
                let definition = if i == LABELS.len() { 2 } else { i };
                let delta = if index > 0 && comparable(reference, *col, definition) {
                    difference(base, value, i == 0)
                } else {
                    None
                };
                let id = format!("comparison-{index}-{i}");
                cell()
                    .child(div().child(super::measures::reading(view, id.clone(), label, value)))
                    .when_some(delta, |c, text| {
                        c.child(
                            div()
                                .text_xs()
                                .child(delta_cell(view, id, label, base, value, text)),
                        )
                    })
            },
        )));
    }
    table
}

fn delta_cell(
    view: &AgentReplay,
    id: String,
    label: &'static str,
    from: Metric,
    to: Metric,
    text: String,
) -> detail::WithDetail {
    let (a, b) = from
        .value
        .zip(to.value)
        .expect("écart calculé sur deux mesures");
    let sign = if b < a {
        "−"
    } else if b == a {
        ""
    } else {
        "+"
    };
    let full = super::measures::exact(super::measures::metric(Some(a.abs_diff(b)), false), label);
    super::measures::display(
        view,
        format!("{id}-delta"),
        label,
        text,
        format!("Écart · {sign}{full}"),
        true,
    )
}

fn comparable(a: Column<'_>, b: Column<'_>, index: usize) -> bool {
    if (a.session.origin == Origin::Agent) != (b.session.origin == Origin::Agent) {
        return false;
    }
    // Les tours d’assistant, invocations OTel et tours Codex n’ont pas la même unité.
    if a.harness != b.harness
        && (matches!(a.harness, Harness::Claude | Harness::Antigravity)
            || matches!(b.harness, Harness::Claude | Harness::Antigravity))
        && matches!(index, 1..=3)
    {
        return false;
    }
    index != 1 || (a.harness == b.harness && a.session.native == b.session.native)
}

pub(super) fn amount(n: u64, duration: bool) -> String {
    if !duration {
        let (scale, suffix) = match n {
            0..1000 => return n.to_string(),
            1000..1_000_000 => (1_000, "k"),
            1_000_000..1_000_000_000 => (1_000_000, "M"),
            _ => (1_000_000_000, "G"),
        };
        let tenths = ((n as u128 * 10 + scale / 2) / scale) as u64;
        return if tenths.is_multiple_of(10) {
            format!("{}{suffix}", tenths / 10)
        } else {
            format!("{},{}{suffix}", tenths / 10, tenths % 10)
        };
    }
    if n < 1000 {
        return format!("{n} ms");
    }
    let seconds = n / 1000;
    if seconds >= 3600 {
        return format!("{} h {:02} min", seconds / 3600, seconds / 60 % 60);
    }
    if seconds >= 60 {
        return format!("{} min {:02} s", seconds / 60, seconds % 60);
    }
    format!("{seconds} s")
}

pub(super) fn format_metric(metric: Metric, duration: bool) -> String {
    let Some(value) = metric.value else {
        return "—".into();
    };
    let mut text = amount(value, duration);
    if metric.partial {
        text.push_str(" *");
    }
    text
}

fn percentage(value: u64, base: u64) -> String {
    format!("{:.1}", value as f64 * 100. / base as f64).replace('.', ",")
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
        let percent = percentage(diff, a);
        text.push_str(&format!(" · {sign}{percent} %"));
    }
    Some(text)
}

fn compactions(col: Column<'_>, view: &AgentReplay, p: Palette, periods: bool) -> Div {
    let zone = &view.time_zone;
    div().child(
        div()
            .id(super::list::identity(col.harness, col.session))
            .children(
                col.session
                    .stats
                    .compactions
                    .iter()
                    .enumerate()
                    .map(|(i, event)| {
                        let time = event
                            .timestamp
                            .as_deref()
                            .and_then(|stamp| time::local(stamp, zone))
                            .map(|at| format!(" · {}", at.strftime("%F %T")))
                            .unwrap_or_default();
                        div()
                            .mt_2p5()
                            .child(format!("{} · Événement {}{time}", i + 1, event.position))
                            .child(p.note(format!(
                                "{} · {}",
                                event.model.as_deref().unwrap_or("Modèle inconnu"),
                                event.status
                            )))
                            .child(overview::impact(event, periods, view, p))
                    }),
            ),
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
        assert_eq!(format_metric(metric(140237), false), "140,2k");
        assert_eq!(format_metric(metric(754386), true), "12 min 34 s");
        assert_eq!(format_metric(metric(4080123), true), "1 h 08 min");
        assert_eq!(format_metric(metric(123), true), "123 ms");
        assert_eq!(
            difference(metric(140_237), metric(140_238), false).as_deref(),
            Some("+1 · +0,0 %")
        );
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
        let mut a = Browser::new(Harness::Codex);
        let mut b = Browser::new(Harness::Copilot);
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
        for harness in [Harness::Claude, Harness::Antigravity] {
            let imported = Column {
                harness,
                session: reference.session,
            };
            for index in 1..=3 {
                assert!(!comparable(reference, imported, index));
            }
            assert!(reference.key() != imported.key());
            assert!(comparable(reference, imported, 4));
        }
        let values = reference.session.stats.measures();
        let child_key = child.key();
        drop(candidates);
        a.comparison.show_picker(true);
        a.comparison.toggle(child_key.clone());
        a.comparison.toggle(other.key());
        let mut fresh = sources.load(Harness::Codex);
        fresh.sessions.reverse();
        let mut c = Browser::new(Harness::Claude);
        let mut d = Browser::new(Harness::Antigravity);
        refresh([&mut b, &mut a, &mut c, &mut d], Harness::Codex, fresh);
        assert!(
            candidate(&a, [&b, &c, &d], a.cursor)
                .unwrap()
                .matches(&child_key)
        );
        assert_eq!(a.comparison.selected.len(), 2);
        assert_eq!(a.section, 2);
        assert_eq!(
            a.library.as_ref().unwrap().sessions[a.session]
                .stats
                .measures(),
            values
        );
        a.cursor = a.threads.len() - 1;
        assert_eq!(
            candidate(&a, [&b, &c, &d], a.cursor).unwrap().harness,
            Harness::Copilot
        );
        refresh(
            [&mut b, &mut a, &mut c, &mut d],
            Harness::Copilot,
            Library::default(),
        );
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
