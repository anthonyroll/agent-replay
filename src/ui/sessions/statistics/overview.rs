use super::super::measures::{self, display, metric, milliseconds, reading};
use super::{AgentReplay, Column, Context, Div, LABELS, Palette, div, heading, models, row};
use super::{amount, format_metric};
use crate::imports::stats::Compaction;
use gpui_kit::prelude::*;

pub(super) fn render(
    view: &AgentReplay,
    col: Column<'_>,
    periods: bool,
    cx: &Context<AgentReplay>,
    p: Palette,
) -> Div {
    let stats = &col.session.stats;
    div()
        .px_5()
        .child(
            row()
                .mb_3()
                .gap_3()
                .flex_wrap()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(heading(col.origin()))
                        .child(p.note(format!("{} · {}", col.scope(), models(col.session)))),
                )
                .child(super::picker_button("Comparer…", view, cx)),
        )
        .when(!stats.compactions.is_empty(), |d| {
            let can_compare = stats.compactions.iter().any(|e| e.periods.is_some());
            let title =
                row()
                    .mt_5()
                    .child(heading("Compactages").flex_1())
                    .when(can_compare, |r| {
                        let label = if periods {
                            "Masquer les périodes"
                        } else {
                            "Comparer les périodes"
                        };
                        r.child(p.button("compare-periods", label, cx, |v, _| {
                            let state = &mut v.current_browser().comparison;
                            state.periods = !state.periods;
                        }))
                    });
            d.child(title)
                .child(super::compactions(col, view, p, periods))
        })
        .child(details(view, col.session, p))
}

pub(in crate::ui::sessions) fn details(
    view: &AgentReplay,
    session: &crate::imports::Session,
    p: Palette,
) -> Div {
    let stats = &session.stats;
    let values = stats.measures();
    let trace = view.browsers().0.timeline.trace();
    let partial =
        trace.is_some_and(|tr| tr.lanes.get(&None).map_or(tr.partial, |lane| lane.partial));
    let detail = trace.map(|tr| &tr.details);
    let item = |name: &'static str, value| {
        row()
            .py_1()
            .gap_1()
            .border_b_1()
            .border_color(p.line)
            .child(p.note(name).flex_1().min_w_0())
            .child(reading(view, format!("stat-{name}"), name, value))
    };
    let section = |indices: &[usize]| {
        div()
            .flex_1()
            .min_w_0()
            .children(indices.iter().map(|&ix| item(LABELS[ix], values[ix])))
    };
    let activity = section(&[0, 1, 4, 5, 6])
        .child(item(
            measures::TOOLS,
            milliseconds(detail.and_then(|d| d.tools), partial),
        ))
        .child(item(
            measures::WAITS,
            milliseconds(detail.and_then(|d| d.waits), partial),
        ))
        .child(item(
            measures::FIRST_EDIT,
            milliseconds(detail.and_then(|d| d.first_edit), partial),
        ));
    let edits = section(&[2, 3, 7, 8, 9])
        .child(item(measures::CONSUMED, stats.consumed_tokens()))
        .child(item(
            measures::REREADS,
            metric(detail.and_then(|d| d.rereads), stats.incomplete),
        ));
    let rate =
        |id: &'static str, name: &'static str, pair: Option<(u64, u64)>, unit: &'static str| {
            let mut line = row().gap_2().py_1().child(p.note(name).flex_1());
            if let Some((n, d)) = pair {
                let percent = super::percentage(n, d);
                let percent = percent.trim_end_matches(",0");
                let text = format!("{percent} % · {n} / {d} {unit}");
                line = line.child(display(view, id, name, text.clone(), text, true));
            } else {
                line = line.child(p.status(id, "—"));
            }
            line
        };
    let frequency = values[6]
        .value
        .zip(values[1].value)
        .filter(|&(_, turns)| turns > 0 && !values[1].partial && !values[6].partial);
    div().mt_3()
        .child(heading("Mesures du fil"))
        .child(row().gap_4().child(activity).child(edits))
        .when(!session.agents.is_empty(), |d| d.child(threads(view, session, p)))
        .child(p.note("— Indisponible     * Total partiel").mt_2())
        .child(p.note("Durées des outils et attentes explicites sans chevauchement. Délai depuis le premier événement daté. Une relecture ne prouve pas une correction."))
        .child(heading("Taux du fil").mt_4())
        .child(rate("failure-rate", measures::FAILURE, stats.failure_ratio(), "appels terminés"))
        .child(rate("cache-rate", measures::CACHE, stats.cache_ratio(), "tokens entrants"))
        .child(rate("compaction-rate", measures::FREQUENCY, frequency, "tours"))
        .child(p.note("Appels identifiés et dédupliqués, entrées incluant le cache, compactages pour 100 tours. Une base absente, nulle ou incertaine exclut le taux."))
        .child(costs(session, view, p))
}

fn threads(view: &AgentReplay, session: &crate::imports::Session, p: Palette) -> Div {
    let trace = view.browsers().0.timeline.trace();
    let total = super::super::agents::tokens_for(std::iter::once(session).chain(&session.agents));
    let cell = || div().flex_1().min_w_0().text_right();
    div()
        .mt_3()
        .when(view.indicators.detailed, |d| {
            d.child(
                row()
                    .child(p.note("Sous-agents").flex_1())
                    .child(cell().child(p.note(measures::ACTIVE)))
                    .child(cell().child(p.note(measures::CONSUMED))),
            )
            .children(session.agents.iter().enumerate().map(|(i, agent)| {
                let lane = trace.and_then(|t| t.lanes.get(&Some(i)));
                let active =
                    milliseconds(lane.and_then(|l| l.active), lane.is_some_and(|l| l.partial));
                row()
                    .py_1()
                    .child(
                        p.note(super::agent_label(agent))
                            .flex_1()
                            .min_w_0()
                            .truncate(),
                    )
                    .child(cell().child(reading(
                        view,
                        format!("agent-active-{}", agent.id),
                        measures::ACTIVE,
                        active,
                    )))
                    .child(cell().child(reading(
                        view,
                        format!("agent-consumed-{}", agent.id),
                        measures::CONSUMED,
                        agent.stats.consumed_tokens(),
                    )))
            }))
        })
        .child(
            row()
                .gap_2()
                .py_2()
                .child(
                    p.note(format!(
                        "Cumul des {} fils · tokens",
                        session.agents.len() + 1
                    ))
                    .flex_1(),
                )
                .child(reading(
                    view,
                    "all-threads-consumed",
                    measures::CONSUMED,
                    total.unwrap_or_default(),
                )),
        )
        .child(p.note("Sous-agents présente les mesures de chaque fil et de ses descendants."))
}

fn line(label: &str, values: [String; 3], p: Palette) -> Div {
    row()
        .py_1()
        .gap_1()
        .border_b_1()
        .border_color(p.line)
        .child(p.note(label.to_owned()).flex_1().min_w_0())
        .children(values.map(|value| div().flex_1().min_w_0().text_right().text_sm().child(value)))
}

fn costs(session: &crate::imports::Session, view: &AgentReplay, p: Palette) -> Div {
    let c = &session.stats.costs;
    let items = [
        ("Skills", &c.skills),
        ("Compactages", &c.compact),
        ("Sorties d’outils", &c.outputs),
    ];
    let mut body = div().mt_5().child(heading("Coûts observés"));
    if items.iter().any(|(_, cost)| cost.count != 0) {
        body = body.child(line(
            "",
            ["Relevés".into(), "Tokens".into(), "Octets".into()],
            p,
        ));
        for (name, cost) in items {
            if cost.count > 0 {
                let label = format!("{name} · {} relevés", cost.count);
                let mut line = row().py_1().child(p.note(name).flex_1());
                for (unit, value) in [
                    (
                        "relevés",
                        metric(Some(cost.count), session.stats.incomplete),
                    ),
                    ("tokens", cost.tokens),
                    ("octets", cost.bytes),
                ] {
                    let full = value.value.map_or_else(
                        || "Indisponible".to_string(),
                        |v| {
                            format!(
                                "{label} · {v} {unit}{}",
                                if value.partial { " (partiel)" } else { "" }
                            )
                        },
                    );
                    line = line.child(div().flex_1().text_right().child(display(
                        view,
                        format!("cost-{name}-{unit}"),
                        measures::COST,
                        format_metric(value, false),
                        full,
                        value.value.is_some(),
                    )));
                }
                body = body.child(line);
            }
        }
    } else {
        body = body.child(
            p.note("Aucun coût attribuable à un skill, un compactage ou une sortie d’outil."),
        );
    }
    let billing = row().mt_3().gap_6().child(
        div()
            .flex_1()
            .child(p.note(measures::BILLED))
            .child(reading(view, "billed", measures::BILLED, c.billed)),
    );
    let rtk = view.rtk && c.rtk.value.is_some();
    let billing = billing.when(rtk, |r| {
        r.child(
            div()
                .flex_1()
                .child(p.note("Tokens économisés · estimation RTK"))
                .child(reading(view, "rtk", measures::RTK, c.rtk)),
        )
    });
    let note = if rtk {
        "Les économies RTK restent séparées de la facturation. Les octets mesurent le volume de texte."
    } else {
        "Les octets mesurent le volume de texte."
    };
    body.child(billing).child(p.note(note).mt_2())
}

fn volume(event: &Compaction, compact: bool) -> String {
    if event.before.is_none() && event.after.is_none() {
        return "Volume de contexte inconnu".into();
    }
    let tokens = |n: Option<u64>| {
        n.map_or_else(
            || "—".into(),
            |v| {
                if compact {
                    amount(v, false)
                } else {
                    v.to_string()
                }
            },
        )
    };
    let mut result = format!(
        "Contexte · {} → {} tokens",
        tokens(event.before),
        tokens(event.after)
    );
    if let Some(rate) = event.reduction() {
        let label = if rate < 0. { "hausse" } else { "réduction" };
        let percentage = format!("{:.1}", rate.abs()).replace('.', ",");
        result.push_str(&format!(" · {label} de {percentage} %"));
    }
    result
}

pub(in crate::ui::sessions) fn impact(
    event: &Compaction,
    periods: bool,
    view: &AgentReplay,
    p: Palette,
) -> Div {
    let mut evidence = Vec::new();
    if let Some(count) = event.removed {
        evidence.push(format!("Messages retirés · {count}"));
    }
    if event.lost_rules.is_empty() {
        evidence.push("Perte de consignes inconnue".into());
    } else {
        let refs = event
            .lost_rules
            .iter()
            .map(|n| format!("AGENTS.md:{n}"))
            .collect::<Vec<_>>();
        evidence.push(format!("Consignes perdues · {}", refs.join(", ")));
    }
    let body = div()
        .my_2()
        .p_3()
        .rounded_md()
        .bg(p.panel)
        .child(display(
            view,
            format!("volume-{}", event.position),
            measures::VOLUME,
            volume(event, true),
            volume(event, false),
            event.before.is_some() || event.after.is_some(),
        ))
        .child(p.note(evidence.join(" · ")).mt_1());
    let unknown = || p.note("Impact indéterminé").mt_2();
    let Some([a, b]) = &event.periods else {
        return body.child(unknown());
    };
    if !periods {
        return body;
    }
    let rows = [
        ("Durée cumulée", a.elapsed_ms, b.elapsed_ms, true),
        ("Tokens consommés", a.tokens, b.tokens, false),
        ("Appels répétés", a.repeats, b.repeats, false),
        ("Essais d’édition", a.attempts, b.attempts, false),
    ];
    let period = |side, first, last| {
        if first == last {
            format!("{side} · {first}")
        } else {
            format!("{side} · {first}–{last}")
        }
    };
    let count = if a.count == 1 {
        "1 tour".into()
    } else {
        format!("{} tours", a.count)
    };
    let headers = [
        period("Avant", a.first, a.last),
        period("Après", b.first, b.last),
        "Écart".into(),
    ];
    let metrics = rows.map(|(label, left, right, duration)| {
        let mut line = row().py_1().gap_1().child(p.note(label).flex_1());
        for (side, value) in [("avant", left), ("après", right)] {
            line = line.child(div().flex_1().text_right().child(reading(
                view,
                format!("{}-{label}-{side}", event.position),
                label,
                metric(value, false),
            )));
        }
        let delta = left.zip(right).map(|(a, b)| {
            (
                if a > b {
                    "−"
                } else if a == b {
                    ""
                } else {
                    "+"
                },
                a.abs_diff(b),
            )
        });
        let cell = div().flex_1().text_right();
        line.child(if let Some((sign, n)) = delta {
            cell.child(display(
                view,
                format!("{}-{label}-delta", event.position),
                label,
                format!("{sign}{}", amount(n, duration)),
                format!("{sign}{}", measures::exact(metric(Some(n), false), label)),
                true,
            ))
        } else {
            cell.child("—")
        })
    });
    let note = "Répétitions par nom d’outil. Essais jusqu’à la première édition confirmée. Ces écarts ne prouvent aucun lien de cause à effet.";
    body.child(line(&format!("{count} par période"), headers, p))
        .children(metrics)
        .child(p.note(note).mt_2())
}
