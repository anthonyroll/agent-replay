use super::{
    AgentReplay, Column, Context, Div, FontWeight, Palette, div, heading, models, px, rgb, row,
};
use super::{amount, format_metric};
use crate::imports::stats::Compaction;
use gpui::prelude::*;

pub(super) fn render(col: Column<'_>, periods: bool, cx: &Context<AgentReplay>, p: Palette) -> Div {
    let stats = &col.session.stats;
    let values = stats.measures();
    let value = |i: usize| super::format_metric(values[i], i == 0);
    let primary = [
        ("Durée observée", 0),
        ("Tokens entrants", 2),
        ("Tokens sortants", 3),
        ("Erreurs", 5),
    ];
    let strip = row()
        .bg(rgb(p.panel))
        .rounded(px(7.))
        .border_1()
        .border_color(rgb(p.line))
        .py(px(14.))
        .children(primary.into_iter().map(|(name, i)| {
            let text = value(i);
            div()
                .flex_1()
                .min_w(px(0.))
                .px(px(11.))
                .when(i != 0, |d| d.border_l_1().border_color(rgb(p.line)))
                .child(p.note(name))
                .child(
                    div()
                        .mt(px(4.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(if text.len() > 10 {
                            14.
                        } else if text.len() > 7 {
                            17.
                        } else {
                            21.
                        }))
                        .line_height(px(26.))
                        .child(text),
                )
        }));
    let item = |name, i| {
        row()
            .py(px(7.))
            .gap(px(8.))
            .border_b_1()
            .border_color(rgb(p.line))
            .child(p.note(name).flex_1())
            .child(value(i))
    };
    let activity = div()
        .flex_1()
        .child(item("Tours", 1))
        .child(item("Appels d’outils", 4))
        .child(item("Compactages", 6));
    let edits = div()
        .flex_1()
        .child(item("Fichiers modifiés", 7))
        .child(item("Lignes ajoutées", 8))
        .child(item("Lignes supprimées", 9));
    div()
        .px(px(20.))
        .child(
            row()
                .mb(px(12.))
                .gap(px(12.))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .child(heading(col.origin()))
                        .child(p.note(format!("{} · {}", col.scope(), models(col.session)))),
                )
                .child(p.button("compare-open", "Comparer", cx, |v, _| {
                    v.current_browser().comparison.show_picker(true)
                })),
        )
        .child(strip)
        .child(row().mt(px(8.)).gap(px(24.)).child(activity).child(edits))
        .child(p.note("— Indisponible     * Total partiel").mt(px(8.)))
        .when(!stats.compactions.is_empty(), |d| {
            let can_compare = stats.compactions.iter().any(|e| e.periods.is_some());
            let title = row()
                .mt(px(20.))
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
            d.child(title).child(super::compactions(col, p, periods))
        })
        .child(costs(col, p))
}

fn line(label: &str, values: [String; 3], p: Palette) -> Div {
    row()
        .py(px(6.))
        .gap(px(4.))
        .border_b_1()
        .border_color(rgb(p.line))
        .child(p.note(label.to_owned()).w(px(150.)))
        .children(values.map(|value| div().flex_1().text_right().child(value)))
}

fn costs(col: Column<'_>, p: Palette) -> Div {
    let c = &col.session.stats.costs;
    let items = [
        ("Skills", &c.skills),
        ("Compactages", &c.compact),
        ("Sorties d’outils", &c.outputs),
    ];
    let mut body = div().mt(px(20.)).child(heading("Coûts observés"));
    if items.iter().any(|(_, cost)| cost.count != 0) {
        body = body.child(line(
            "",
            ["Relevés".into(), "Tokens".into(), "Octets".into()],
            p,
        ));
        for (name, cost) in items {
            if cost.count > 0 {
                body = body.child(line(
                    name,
                    [
                        cost.count.to_string(),
                        format_metric(cost.tokens, false),
                        format_metric(cost.bytes, false),
                    ],
                    p,
                ));
            }
        }
    } else {
        body = body.child(
            p.note("Aucun coût attribuable à un skill, un compactage ou une sortie d’outil."),
        );
    }
    let metric = |name, value| {
        div()
            .flex_1()
            .child(p.note(name))
            .child(format_metric(value, false))
    };
    let billing = row()
        .mt(px(12.))
        .gap(px(24.))
        .child(metric("Tokens facturés", c.billed))
        .child(metric("Tokens économisés · estimation RTK", c.rtk));
    let note = "Les économies RTK restent séparées de la facturation. Les octets mesurent le volume de texte.";
    body.child(billing).child(p.note(note).mt(px(8.)))
}

fn volume(event: &Compaction) -> String {
    if event.before.is_none() && event.after.is_none() {
        return "Volume de contexte inconnu".into();
    }
    let tokens = |n: Option<u64>| n.map_or_else(|| "—".into(), |v| v.to_string());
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

pub(super) fn impact(event: &Compaction, periods: bool, p: Palette) -> Div {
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
        .my(px(8.))
        .p(px(12.))
        .rounded(px(7.))
        .bg(rgb(p.panel))
        .child(volume(event))
        .child(p.note(evidence.join(" · ")).mt(px(3.)));
    let unknown = || p.note("Impact indéterminé").mt(px(8.));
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
        let value = |n: Option<u64>| n.map_or_else(|| "—".into(), |n| amount(n, duration));
        let delta = match left.zip(right) {
            Some((v, w)) if v == w => "=".into(),
            Some((v, w)) => format!(
                "{}{}",
                if v > w { "−" } else { "+" },
                amount(v.abs_diff(w), duration)
            ),
            None => "—".into(),
        };
        line(label, [value(left), value(right), delta], p)
    });
    let note = "Répétitions par nom d’outil. Essais jusqu’à la première édition confirmée. Ces écarts ne prouvent aucun lien de cause à effet.";
    body.child(line(&format!("{count} par période"), headers, p))
        .children(metrics)
        .child(p.note(note).mt(px(8.)))
}
