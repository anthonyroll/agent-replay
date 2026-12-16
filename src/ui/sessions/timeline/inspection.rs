use super::{Action, AgentReplay, Palette, Session, Timeline, Trace, act, row};
use crate::imports::activity::context::Around;
use crate::imports::activity::contributions::{Category, Group, Volume};
use gpui_kit::{
    Context, Div, KeyDownEvent,
    component::{Disableable, Sizable, button::Button},
    div,
    prelude::*,
};

pub(super) struct Inspection {
    groups: Vec<Group>,
    pub open: Option<usize>,
    pub offset: usize,
}

fn name(category: Category) -> &'static str {
    match category {
        Category::System => "Instructions système",
        Category::Definitions => "Définitions d’outils",
        Category::Conversation => "Conversation",
        Category::Project => "Instructions du projet",
        Category::User => "Instructions utilisateur",
        Category::Message => "Messages",
        Category::Skill => "Skills",
        Category::Mcp => "Définitions MCP",
        Category::Call => "Appels d’outils",
        Category::Result => "Résultats d’outils",
        Category::Summary => "Résumés",
        Category::Other => "Autres éléments",
    }
}

fn volume(value: Volume) -> String {
    match value {
        Volume::Tokens(n) => format!("{} observés", number(n)),
        Volume::Bytes(n) => format!(
            "{} estimés · {} octets UTF-8 ÷ 4, arrondi supérieur",
            number(n.div_ceil(4)),
            number(n)
        ),
        Volume::Unknown => "volume inconnu".into(),
    }
}

fn control(id: String, text: String, action: Action, cx: &Context<AgentReplay>) -> Button {
    Button::new(id)
        .small()
        .outline()
        .label(text)
        .on_click(cx.listener(move |view, _, window, cx| act(view, action, window, cx)))
}

impl Inspection {
    fn key(&self, key: &str) -> Option<Action> {
        Some(match key {
            "i" => Action::Inspect,
            "home" => Action::Initial,
            "left" => Action::Step(-1),
            "right" => Action::Step(1),
            "enter" if !self.groups.is_empty() => match self.open {
                Some(i) => Action::Source(self.groups[i].sources[self.offset].0),
                None => Action::Category(0),
            },
            _ => return None,
        })
    }

    fn categories(&self, trace: &Trace, cx: &Context<AgentReplay>, p: Palette) -> Div {
        let mut body = div().mt_2().flex().flex_col().gap_1();
        if self.groups.is_empty() {
            return body.child(p.note("Répartition inconnue. Aucune contribution documentée."));
        }
        for (i, group) in self.groups.iter().enumerate() {
            let category = group.category;
            let expanded = self.open == Some(i);
            let total = match group.observed {
                Some(n) if group.partial => format!("{} · total partiel", number(n)),
                Some(n) => format!("{} observés", number(n)),
                None => "total inconnu".to_owned(),
            };
            let scope = if group.snapshot {
                "Relevé"
            } else {
                "Événements"
            };
            let label = format!(
                "{} {} · {total} · {scope}",
                if expanded { "−" } else { "+" },
                name(category)
            );
            body = body.child(row().child(control(
                format!("category-{category:?}"),
                label,
                Action::Category(i),
                cx,
            )));
            if !expanded {
                continue;
            }
            let count = group.sources.len();
            let mut rows = div().pl_3().flex().flex_col().gap_1().child(p.status(
                "context-coverage",
                format!(
                    "{count} contribution{} · {total}",
                    if count == 1 { "" } else { "s" }
                ),
            ));
            const PAGE: usize = 12;
            for &(index, value) in group.sources.iter().skip(self.offset).take(PAGE) {
                let event = &trace.events[index];
                let id = format!("source-{category:?}-{}-{index}", event.position);
                let label = format!("Événement {} · {}", event.position, volume(value));
                rows = rows.child(row().child(control(id, label, Action::Source(index), cx)));
            }
            if count > PAGE {
                rows = rows.child(
                    row()
                        .gap_2()
                        .child(
                            control(
                                "context-earlier".into(),
                                "Précédentes".into(),
                                Action::Page(self.offset.saturating_sub(PAGE)),
                                cx,
                            )
                            .disabled(self.offset == 0),
                        )
                        .child(
                            control(
                                "context-later".into(),
                                "Suivantes".into(),
                                Action::Page(self.offset + PAGE),
                                cx,
                            )
                            .disabled(self.offset + PAGE >= count),
                        ),
                );
            }
            body = body.child(rows);
        }
        body.child(p.note("Les événements du segment documentent des volumes distincts. Leur présence dans le contexte reste incertaine. Ils ne sont pas ajoutés au relevé."))
    }
}

fn number(n: u64) -> String {
    let mut text = n.to_string();
    for i in (1..text.len()).rev().skip(2).step_by(3) {
        text.insert(i, ' ');
    }
    text
}

pub(super) fn current(
    trace: &Trace,
    cursor: usize,
    zone: &jiff::tz::TimeZone,
    precise: bool,
) -> String {
    let Some((source, reading)) = trace.reading(cursor) else {
        return "Occupation inconnue · aucun relevé daté applicable".into();
    };
    let mut text = format!(
        "{} · {} tokens observés",
        if !precise && let Some(at) = source.at {
            crate::ui::time::clock(at, zone)
        } else {
            crate::ui::time::stamp(source, zone)
        },
        number(reading.tokens)
    );
    if let Some(limit) = reading.limit {
        text.push_str(&format!(
            " · {:.0} %",
            reading.tokens as f64 * 100. / limit as f64
        ));
    }
    text
}

fn compaction(
    tr: &Trace,
    cursor: usize,
    session: &Session,
    view: &AgentReplay,
    around: &Around,
    p: Palette,
    cx: &Context<AgentReplay>,
) -> Div {
    let selected = &tr.events[cursor];
    let button = |id: &'static str, text: &'static str, action: Action| {
        control(id.into(), text.into(), action, cx)
    };
    let thread = selected
        .agent
        .and_then(|i| session.agents.get(i))
        .unwrap_or(session);
    let marker = thread
        .stats
        .compactions
        .iter()
        .find(|m| m.position == selected.position);
    let side = |name: &str, declared: Option<u64>, index: Option<usize>| {
        if let Some(tokens) = declared {
            format!("{name} {} tokens · compactage", number(tokens))
        } else if let Some(i) = index {
            format!("{name} · {}", current(tr, i, &view.time_zone, true))
        } else {
            format!("{name} inconnu")
        }
    };
    let before = side("Avant", marker.and_then(|m| m.before), around.before);
    let after = side(
        "Après",
        marker
            .filter(|m| m.status == "Terminé")
            .and_then(|m| m.after),
        around.after,
    );
    let turns = marker.and_then(|m| m.periods.as_ref()).map_or_else(
        || "Tours non comparables".to_owned(),
        |[a, _]| {
            format!(
                "{} tour{} de chaque côté",
                a.count,
                if a.count == 1 { "" } else { "s" }
            )
        },
    );
    let loss = if marker.is_some_and(|m| !m.lost_rules.is_empty()) {
        "perte signalée dans le journal"
    } else {
        "perte inconnue"
    };
    let [a, b] = around.errors;
    let [left, right] = around.rereads;
    let mut content = div().child(p.status("context-pair", format!("{before} → {after} · {turns}")))
                .child(row().gap_2()
                    .when_some(around.before, |bar, i| bar.child(button("context-before", "Relevé précédent", Action::Select(i))))
                    .when_some(around.after.filter(|&i| i != cursor), |bar, i| bar.child(button("context-after", "Relevé suivant", Action::Select(i)))))
                .child(p.status("context-observations", format!("Erreurs · {a} → {b} · Relectures confirmées (view) · {left} → {right} · Consignes · {loss}")))
                .child(p.note("Événements datés du fil entre compactages. Aucune causalité établie."));
    if let Some(marker) = marker {
        content = content.child(super::super::statistics::impact(marker, true, view, p));
    }

    content
}

impl Timeline {
    pub(super) fn inspect(&mut self) {
        if let Some(trace) = &self.trace {
            self.inspection = Some(Inspection {
                groups: trace.groups(self.cursor),
                open: None,
                offset: 0,
            });
        }
    }

    pub(super) fn restore_context(&mut self) {
        if let Some(cursor) = self.context_back {
            self.select(cursor);
            self.context_back = None;
        }
    }

    pub(super) fn inspector(
        &self,
        panel: &Inspection,
        view: &AgentReplay,
        session: &Session,
        key: String,
        cx: &Context<AgentReplay>,
        p: Palette,
    ) -> Div {
        let tr = self.trace.as_ref().unwrap();
        let selected = &tr.events[self.cursor];
        let button = |id: &'static str, text: &'static str, action: Action| {
            control(id.into(), text.into(), action, cx)
        };
        let mut content = div().pb_6().child(p.status(
            "context-current",
            current(tr, self.cursor, &view.time_zone, true),
        ));
        let history = tr.history(selected.agent);
        let peak = history
            .and_then(|h| h.peak)
            .map_or_else(|| "inconnu".into(), number);
        let initial = history.and_then(|h| h.initial);
        let start = match initial {
            Some(i) if i <= self.cursor => {
                format!("Initial · {}", current(tr, i, &view.time_zone, true))
            }
            Some(_) => "Avant le relevé initial".into(),
            None => "État initial inconnu".into(),
        };
        content = content.child(p.status(
            "context-initial",
            format!("{start} · Pic observé du fil · {peak}"),
        ));
        if let Some((_, reading)) = tr.reading(self.cursor) {
            let mut balance = reading.remainder().map_or_else(
                || "Répartition incompatible avec le total".into(),
                |n| format!("{} non attribués", number(n)),
            );
            if let Some(limit) = reading.limit {
                balance.push_str(&format!(
                    " · {} disponibles sur {}",
                    number(limit - reading.tokens),
                    number(limit)
                ));
            } else {
                balance.push_str(" · capacité inconnue ou incompatible");
            }
            content = content.child(p.status("context-balance", balance));
        }
        let thread = selected.agent.map_or_else(
            || session.source().to_owned(),
            |i| format!("{} · Agent {}", session.source(), i + 1),
        );
        let around = history.and_then(|h| h.around(self.cursor));
        let rules = selected
            .edit
            .map(|_| self.cursor)
            .or_else(|| around.as_ref().and_then(|a| a.edit));
        if let Some(around) = &around {
            content = content.child(compaction(tr, self.cursor, session, view, around, p, cx));
        }
        content = content.child(panel.categories(tr, cx, p));
        let next = history.and_then(|h| h.next_compaction(self.cursor));
        div().flex_1().min_h_0().flex().flex_col().child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .px_3()
                .gap_2()
                .id("context-inspector")
                .track_focus(&view.detail_focus)
                .border_1()
                .border_color(gpui_kit::transparent_black())
                .focus_visible(move |s| s.border_color(p.focus))
                .on_key_down(cx.listener(|view, e: &KeyDownEvent, window, cx| {
                    if e.keystroke.modifiers == Default::default()
                        && let Some(action) = view
                            .current_browser()
                            .timeline
                            .inspection
                            .as_ref()
                            .and_then(|panel| panel.key(&e.keystroke.key))
                    {
                        cx.stop_propagation();
                        act(view, action, window, cx);
                    }
                }))
                .child(
                    row()
                        .gap_2()
                        .child(button("context-close", "← Timeline", Action::Inspect))
                        .child(
                            button("context-prev", "←", Action::Step(-1))
                                .tooltip("Événement précédent")
                                .disabled(self.cursor == 0),
                        )
                        .child(
                            button("context-next", "→", Action::Step(1))
                                .tooltip("Événement suivant")
                                .disabled(self.cursor + 1 == tr.events.len()),
                        )
                        .child(
                            button("context-start", "Initial", Action::Initial)
                                .tooltip("Relevé initial du fil (Début)")
                                .disabled(initial.is_none()),
                        )
                        .when_some(next, |bar, i| {
                            bar.child(
                                button("context-compaction", "Compactage", Action::Select(i))
                                    .tooltip("Compactage suivant du fil"),
                            )
                        })
                        .when_some(rules, |bar, i| {
                            bar.child(button("context-rules", "Règles", Action::Rules(i)).tooltip(
                                format!(
                                    "Règles de l’édition {} · {}",
                                    tr.events[i].edit.unwrap() + 1,
                                    crate::ui::time::stamp(&tr.events[i], &view.time_zone)
                                ),
                            ))
                        }),
                )
                .child(p.status(
                    "context-cursor",
                    format!(
                        "{thread} · {} · {}",
                        crate::ui::time::stamp(selected, &view.time_zone),
                        selected.label
                    ),
                ))
                .child(div().min_h_0().flex_1().child(crate::ui::reader::document(
                    format!("context-{key}-{}", self.cursor),
                    "Répartition du contexte",
                    content,
                ))),
        )
    }
}
