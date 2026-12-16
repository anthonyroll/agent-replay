use super::{
    AgentReplay, Palette, Session, row,
    statistics::{amount, format_metric},
};
use crate::{imports::stats::Metric, ui::theme::Tint};
use gpui_kit::{
    App, Context, Div, FocusHandle, FontWeight, RenderOnce, TestSupportExt, Window, anchored,
    base::Button,
    component::{Selectable, Sizable, button::Button as Control},
    deferred, div,
    prelude::*,
    rems,
};

pub(super) const ACTIVE: &str = "Durée active";
pub(super) const CONSUMED: &str = "Tokens consommés";
pub(super) const PEAK: &str = "Pic de contexte";
pub(super) const RTK: &str = "Estimation RTK";
pub(super) const BILLED: &str = "Tokens facturés";
pub(super) const TOOLS: &str = "Durée des outils";
pub(super) const WAITS: &str = "Attentes attestées";
pub(super) const FIRST_EDIT: &str = "Première édition";
pub(super) const REREADS: &str = "Relectures";
pub(super) const COST: &str = "Coûts observés";
pub(super) const VOLUME: &str = "Volume de contexte";
pub(super) const FAILURE: &str = "Taux d’échec";
pub(super) const CACHE: &str = "Réutilisation du cache";
pub(super) const FREQUENCY: &str = "Fréquence des compactages";

fn unit(name: &str) -> &'static str {
    match name {
        ACTIVE | TOOLS | WAITS | FIRST_EDIT | "Durée observée" | "Durée cumulée" => "ms",
        "Tours" => "tours",
        "Appels d’outils" | "Appels répétés" => "appels",
        "Erreurs" => "erreurs",
        "Compactages" => "compactages",
        "Fichiers modifiés" => "fichiers",
        "Lignes ajoutées" | "Lignes supprimées" => "lignes",
        "Essais d’édition" => "essais",
        REREADS => "relectures",
        _ => "tokens",
    }
}

pub(super) fn metric(value: Option<u64>, partial: bool) -> Metric {
    Metric { value, partial }
}

pub(super) fn milliseconds(ns: Option<i128>, partial: bool) -> Metric {
    metric(ns.and_then(|n| (n / 1_000_000).try_into().ok()), partial)
}

pub(super) fn exact(value: Metric, name: &str) -> String {
    let Some(n) = value.value else {
        return "Indisponible".into();
    };
    let suffix = if value.partial { " (partiel)" } else { "" };
    format!("{n} {}{suffix}", unit(name))
}

struct Interaction {
    focus: FocusHandle,
    hover: bool,
}

// Le même texte sert au lecteur d’écran et à l’infobulle, au clavier comme à la souris.
#[derive(gpui_kit::IntoElement)]
pub(super) struct Measure {
    id: String,
    button: Button,
    detail: String,
}

impl RenderOnce for Measure {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = Palette::current(cx);
        let state =
            window.use_keyed_state(format!("precision-{}", self.id), cx, |_, cx| Interaction {
                focus: cx.focus_handle().tab_stop(true),
                hover: false,
            });
        let focused = state.read(cx).focus.is_focused(window);
        let show = focused || state.read(cx).hover;
        let focus = state.read(cx).focus.clone();
        let text = self.detail;
        self.button
            .track_focus(&focus)
            .accessibility_label(text.clone())
            .rounded_sm()
            .border_1()
            .border_color(if focused {
                p.focus
            } else {
                gpui_kit::transparent_black()
            })
            .hover(move |s| s.bg(p.hover))
            .on_hover(move |inside, window, cx| {
                state.update(cx, |s, _| s.hover = *inside);
                window.refresh();
            })
            .when(show, |b| {
                b.child(deferred(
                    anchored().snap_to_window().child(
                        div()
                            .id(format!("exact-{}", self.id))
                            .test_support()
                            .role(gpui_kit::Role::Status)
                            .aria_label(text.clone())
                            .bg(p.panel)
                            .border_1()
                            .border_color(p.line)
                            .rounded_md()
                            .px_2()
                            .py_1()
                            .text_sm()
                            .text_color(p.text)
                            .max_w(rems(27.))
                            .child(text),
                    ),
                ))
            })
    }
}

pub(super) fn reading(
    view: &AgentReplay,
    id: impl Into<String>,
    name: &'static str,
    value: Metric,
) -> Measure {
    let short = format_metric(value, unit(name) == "ms");
    let full = exact(value, name);
    display(view, id, name, short, full, value.value.is_some())
}

pub(super) fn display(
    view: &AgentReplay,
    id: impl Into<String>,
    name: &'static str,
    text: String,
    full: String,
    known: bool,
) -> Measure {
    let id = id.into();
    let tint = view.indicators.colors.get(name).filter(|_| known);
    let value = div()
        .min_w_0()
        .truncate()
        .when_some(tint, |s, tint| s.text_color(tint.color(view.appearance)))
        .child(text);
    Measure {
        button: Button::new(id.clone()).min_w_0().child(value),
        id,
        detail: format!("{name} · {full}"),
    }
}

pub(super) fn summary(
    view: &AgentReplay,
    session: &Session,
    cx: &Context<AgentReplay>,
    p: Palette,
) -> Div {
    let b = view.browsers().0;
    let trace = b.timeline.trace();
    let lane = trace.and_then(|tr| tr.lanes.get(&None));
    let active = match lane {
        Some(l) => milliseconds(l.active, l.partial),
        None => milliseconds(
            trace.and_then(|tr| tr.active()),
            trace.is_some_and(|tr| tr.partial),
        ),
    };
    let peak = metric(
        trace.and_then(|tr| tr.history(None)?.peak),
        session.stats.incomplete,
    );
    let capacity = trace.and_then(|tr| tr.details.peak_limit);
    let values = session.stats.measures();
    let items = [
        ("summary-active", ACTIVE, active),
        (
            "summary-consumed",
            CONSUMED,
            session.stats.consumed_tokens(),
        ),
        ("summary-peak", PEAK, peak),
        ("summary-compactions", "Compactages", values[6]),
        ("summary-errors", "Erreurs", values[5]),
    ];
    row()
        .flex_shrink_0()
        .bg(p.panel)
        .rounded_md()
        .children(items.map(|(id, name, value)| {
            let mut item = if name == PEAK
                && value.value.is_some()
                && let Some(limit) = capacity
            {
                display(
                    view,
                    id,
                    name,
                    format!("{} / {}", format_metric(value, false), amount(limit, false)),
                    format!("{} sur {limit} tokens", exact(value, name)),
                    true,
                )
            } else {
                reading(view, id, name, value)
            };
            item.button = item
                .button
                .w_full()
                .justify_center()
                .font_weight(FontWeight::SEMIBOLD)
                .cursor_pointer()
                .on_click(cx.listener(move |view, _, window, cx| {
                    let b = view.current_browser();
                    b.comparison = Default::default();
                    b.section = 2;
                    window.focus(&view.detail_focus, cx);
                    view.selection_changed(cx);
                }));
            div()
                .flex_1()
                .min_w_0()
                .text_center()
                .child(p.note(name).text_xs().truncate())
                .child(item)
        }))
}

pub(super) fn controls(view: &AgentReplay, cx: &Context<AgentReplay>) -> Div {
    row()
        .gap_1()
        .flex_shrink_0()
        .child(
            Control::new("detail-mode")
                .small()
                .outline()
                .label(if view.indicators.detailed {
                    "Mode simple"
                } else {
                    "Mode détaillé"
                })
                .on_click(cx.listener(|v, _, _, cx| {
                    v.indicators.detailed = !v.indicators.detailed;
                    for b in v.all_browsers_mut() {
                        b.timeline.expanded = None;
                    }
                    v.save_appearance(cx);
                })),
        )
        .child(
            Control::new("indicator-colors")
                .small()
                .outline()
                .label("Couleurs")
                .selected(view.color_picker.is_some())
                .on_click(cx.listener(|v, _, _, cx| {
                    v.color_picker = v.color_picker.is_none().then_some(ACTIVE);
                    cx.notify();
                })),
        )
}

pub(super) fn colors(
    view: &AgentReplay,
    session: &Session,
    cx: &Context<AgentReplay>,
    p: Palette,
) -> Div {
    let names = [ACTIVE, CONSUMED, PEAK]
        .into_iter()
        .chain(super::statistics::LABELS)
        .chain([
            BILLED,
            TOOLS,
            WAITS,
            FIRST_EDIT,
            REREADS,
            COST,
            VOLUME,
            FAILURE,
            CACHE,
            FREQUENCY,
            "Durée cumulée",
            "Appels répétés",
            "Essais d’édition",
        ])
        .chain((view.rtk && session.stats.costs.rtk.value.is_some()).then_some(RTK))
        .collect::<Vec<_>>();
    let index = names
        .iter()
        .position(|name| Some(*name) == view.color_picker)
        .unwrap_or(0);
    let selected = names[index];
    let choice = view.indicators.colors.get(selected).copied();
    let switch = |id: &'static str, label: &'static str, name: &'static str| {
        Control::new(id)
            .small()
            .outline()
            .label(label)
            .on_click(cx.listener(move |v, _, _, cx| {
                v.color_picker = Some(name);
                cx.notify();
            }))
    };
    let tints = [
        ("Neutre", None),
        ("Bleu", Some(Tint::Blue)),
        ("Violet", Some(Tint::Purple)),
        ("Vert", Some(Tint::Green)),
        ("Orange", Some(Tint::Orange)),
    ];
    div()
        .px_3()
        .py_1()
        .bg(p.panel)
        .flex_shrink_0()
        .child(
            row()
                .gap_2()
                .child(
                    switch(
                        "indicator-prev",
                        "←",
                        names[(index + names.len() - 1) % names.len()],
                    )
                    .tooltip("Indicateur précédent"),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(p.status("indicator-name", selected)),
                )
                .child(
                    switch("indicator-next", "→", names[(index + 1) % names.len()])
                        .tooltip("Indicateur suivant"),
                ),
        )
        .child(row().gap_1().mt_1().children(tints.map(|(name, tint)| {
            Control::new(name)
                .small()
                .outline()
                .label(name)
                .selected(tint == choice)
                .on_click(cx.listener(move |v, _, _, cx| {
                    if let Some(tint) = tint {
                        v.indicators.colors.insert(selected.into(), tint);
                    } else {
                        v.indicators.colors.remove(selected);
                    }
                    v.save_appearance(cx);
                }))
        })))
}
