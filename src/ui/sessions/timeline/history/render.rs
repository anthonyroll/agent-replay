use super::super::{Action, AgentReplay, Event, Palette, Trace, act, duration, row};
use super::{Content, Fold, History, Line, Step};
use crate::{
    imports::activity::{
        Track,
        narrative::{ActionKind, FactKind},
    },
    ui::{brand, sessions::agent_label, time},
};
use gpui_kit::{
    Animation, AnimationExt, Context, FontWeight, Role, TestSupportExt, Window, base::Button,
    component::scroll::ScrollableElement, div, list, prelude::*, rems,
};
use jiff::tz::TimeZone;
use std::time::Duration;

pub(in crate::ui::sessions::timeline) fn description(e: &Event, zone: &TimeZone) -> String {
    if e.track == Track::Break
        && let Some(s) = &e.span
    {
        return format!(
            "Pause · {} → {} · {}",
            time::clock(s.start, zone),
            time::clock(s.end, zone),
            duration(Some(s.end - s.start))
        );
    }
    let Some(fact) = e.fact.as_deref() else {
        return e.label.clone();
    };
    match &fact.kind {
        FactKind::User(_) => "Votre demande".into(),
        FactKind::Assistant { .. } => "Message de l’assistant".into(),
        FactKind::Action {
            nature,
            name,
            target,
        } => {
            let verb = match nature {
                ActionKind::Read => "Lire",
                ActionKind::Search => "Rechercher",
                ActionKind::Edit => "Modifier",
                ActionKind::EditRequest => "Demander une édition",
                ActionKind::Command => "Exécuter",
                ActionKind::Mcp => "Appeler le serveur MCP",
                ActionKind::Skill => "Utiliser le skill",
                ActionKind::Agent => "Lancer un sous-agent",
                ActionKind::Other => "Appeler",
            };
            format!("{verb} · {}", target.as_ref().unwrap_or(name))
        }
        FactKind::Result { blocked: true, .. } => "Action bloquée · permission refusée".into(),
        FactKind::Result {
            error: Some(error), ..
        }
        | FactKind::Error { error: Some(error) } => format!("Erreur · {error}"),
        FactKind::Result {
            success: Some(false),
            ..
        } => "Échec de l’outil".into(),
        _ if e.track == Track::Compaction => "Compactage du contexte".into(),
        _ if fact.model.is_some() => {
            format!("Changement de modèle · {}", fact.model.as_ref().unwrap())
        }
        _ => e.label.clone(),
    }
}

pub(in crate::ui::sessions::timeline) fn summary(
    e: &Event,
    zone: &TimeZone,
    detailed: bool,
) -> String {
    let thread = e
        .agent
        .map_or(String::new(), |i| format!(" · Agent {}", i + 1));
    let stamp = if detailed {
        time::stamp(e, zone)
    } else {
        e.at.map_or_else(|| "Sans date".into(), |at| time::clock(at, zone))
    };
    let label = if !detailed && e.track == Track::Break {
        "Pause".into()
    } else {
        description(e, zone)
    };
    format!("{stamp} · {label}{thread}")
}

fn metadata(e: &Event, zone: &TimeZone, source: &str) -> String {
    let mut parts = vec![
        time::stamp(e, zone),
        source.to_owned(),
        format!("n° {}", e.position),
    ];
    if let Some(fact) = &e.fact {
        parts.extend(fact.technical_type.clone());
        if let FactKind::Action { name, .. } = &fact.kind {
            parts.push(name.clone());
        }
        parts.extend(fact.technical_id.clone());
        if let Some(turn) = &fact.turn {
            parts.push(format!("tour {turn}"));
        }
        if let Some(model) = &fact.model {
            parts.push(format!("modèle {model}"));
        }
    }
    if let Some(r) = &e.context {
        parts.push(format!("{} tokens", r.tokens));
    }
    if let Some(s) = &e.span {
        parts.push(duration(Some(s.end - s.start)));
    }
    parts.join(" · ")
}

fn group_label(step: Step, count: usize) -> String {
    let (one, many) = match step {
        Step::Action(ActionKind::Read) => ("lecture", "lectures"),
        Step::Action(ActionKind::Search) => ("recherche", "recherches"),
        Step::Action(ActionKind::Edit) => ("édition", "éditions"),
        Step::Action(ActionKind::EditRequest) => ("demande d’édition", "demandes d’édition"),
        Step::Action(ActionKind::Command) => ("commande", "commandes"),
        Step::Action(ActionKind::Skill) => ("appel de skill", "appels de skills"),
        Step::Action(ActionKind::Agent) => ("lancement de sous-agent", "lancements de sous-agents"),
        Step::Action(ActionKind::Mcp) => ("appel MCP", "appels MCP"),
        Step::Failure => ("erreur", "erreurs"),
        _ => ("autre action", "autres actions"),
    };
    format!("{count} {}", if count == 1 { one } else { many })
}

impl Line {
    fn label(&self, tr: &Trace, agent: &str, zone: &TimeZone, detailed: bool) -> String {
        let e = &tr.events[self.event];
        match self.content {
            Content::Event(Step::Model) => e
                .fact
                .as_ref()
                .and_then(|f| f.model.as_deref())
                .map_or_else(
                    || e.label.clone(),
                    |model| format!("Changement de modèle · {model}"),
                ),
            Content::Messages => "Messages intermédiaires".into(),
            Content::Before => "Avant la période · Vous".into(),
            Content::Agent(0) if !detailed => format!("Sous-agent · {agent}"),
            Content::Agent(n) => format!(
                "Sous-agent · {agent} · {n} erreur{}",
                if n > 1 { "s" } else { "" }
            ),
            Content::Exchange { ref categories, .. } if !categories.is_empty() => categories
                .iter()
                .map(|&(step, n)| group_label(step, n))
                .collect::<Vec<_>>()
                .join(" · "),
            Content::Exchange { groups, edits, .. } => {
                let mut label = match groups {
                    0 => "Messages intermédiaires".into(),
                    1 => "1 groupe d’actions".into(),
                    _ => format!("{groups} groupes d’actions"),
                };
                if edits > 0 {
                    label.push_str(" · ");
                    label.push_str(&group_label(Step::Action(ActionKind::Edit), edits));
                }
                label
            }
            Content::Group {
                step: Step::Failure,
                count,
                ..
            } if detailed => format!("{count} tentatives en échec"),
            Content::Event(Step::Pause) if !detailed => "Pause".into(),
            Content::Group { step, count, files } => {
                let mut label = group_label(step, count);
                if let Some(n) = files {
                    label.push_str(&format!(" · {n} fichier{}", if n > 1 { "s" } else { "" }));
                }
                label
            }
            Content::Event(Step::Failure | Step::Recovery) => {
                let mut label = if self.content == Content::Event(Step::Recovery) {
                    "Réussite après échec".into()
                } else {
                    description(e, zone)
                };
                if let Some(&call) = tr.exchanges.calls.get(&self.event) {
                    label.push_str(" · ");
                    label.push_str(&description(&tr.events[call], zone));
                }
                label
            }
            _ => description(e, zone),
        }
    }

    fn marker(&self, p: Palette) -> (&'static str, gpui_kit::Hsla) {
        match self.content {
            Content::Event(Step::Failure)
            | Content::Group {
                step: Step::Failure,
                ..
            } => ("×", p.red),
            Content::Event(Step::Compaction) => ("◇", p.purple),
            Content::Event(Step::Recovery) => ("✓", p.green),
            Content::Agent(_) => ("⑂", p.text),
            Content::Event(Step::Model) => ("↔", p.text),
            Content::Event(Step::Pause) => ("Ⅱ", p.muted),
            Content::Event(Step::Request | Step::Answer | Step::Message) | Content::Before => {
                ("●", p.text)
            }
            Content::Technical => ("·", p.muted),
            _ => ("├", p.muted),
        }
    }
}

impl Fold {
    fn id(self) -> String {
        match self {
            Self::Agent(i) => format!("branch-{i}"),
            Self::Exchange(i, _) => format!("exchange-{i}"),
            Self::Group(i) => format!("group-{i}"),
            Self::Category(i) => format!("category-{i}"),
            Self::Messages(i) => format!("messages-{i}"),
            Self::Message(i) => format!("message-{i}"),
        }
    }

    fn button(self, open: bool, label: &str, p: Palette, cx: &Context<AgentReplay>) -> Button {
        let message = matches!(self, Self::Message(_));
        let text = match (message, open) {
            (true, true) => "Réduire",
            (true, false) => "Lire la suite",
            (false, true) => "⌄",
            (false, false) => "›",
        };
        let name = if message {
            text.into()
        } else {
            format!("{} · {label}", if open { "Replier" } else { "Déplier" })
        };
        Button::new(self.id())
            .aria_expanded(open)
            .accessibility_label(name)
            .h(rems(1.5))
            .flex_shrink_0()
            .rounded_sm()
            .px_1()
            .when(!message, |b| b.w(rems(1.5)))
            .text_color(if message { p.blue } else { p.text })
            .border_1()
            .border_color(gpui_kit::transparent_black())
            .focus_visible(move |s| s.border_color(p.focus))
            .hover(move |s| s.bg(p.hover))
            .child(text)
            .on_click(cx.listener(move |v, _, _, cx| {
                v.current_browser().timeline.fold_history(self, !open);
                cx.notify();
            }))
    }
}

impl History {
    pub(in crate::ui::sessions::timeline) fn render(
        &self,
        key: String,
        p: Palette,
        cx: &Context<AgentReplay>,
    ) -> impl IntoElement {
        let body = div()
            .id("timeline-events")
            .test_support()
            .role(Role::ListBox)
            .aria_label(if self.journal {
                "Journal technique"
            } else {
                "Historique des échanges"
            })
            .relative()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .on_hover(cx.listener(|v, inside, _, cx| {
                if !inside && v.current_browser().timeline.hover.take().is_some() {
                    cx.notify();
                }
            }));
        if self.rows.is_empty() {
            return body.child(
                row()
                    .gap_1()
                    .child(div().text_color(p.orange).child("⚠"))
                    .child(p.status(
                        "history-empty",
                        "Historique partiel · aucun échange identifiable dans cet intervalle.",
                    )),
            );
        }
        let items = list(
            self.scroll.clone(),
            cx.processor(move |view, ix: usize, window, cx| {
                let browser = view.browsers().0;
                let timeline = &browser.timeline;
                let h = &timeline.history;
                let Some(line) = h.rows.get(ix) else {
                    return div().into_any_element();
                };
                let tr = timeline.trace.as_ref().unwrap();
                let root = &browser.library.as_ref().unwrap().sessions[browser.session];
                let i = line.event;
                let e = &tr.events[i];
                let zone = &view.time_zone;
                let thread = e.agent.or(browser.agent).and_then(|a| root.agents.get(a));
                let agent = thread
                    .map(agent_label)
                    .unwrap_or_else(|| browser.harness.label().to_owned());
                let detailed = h.detailed || h.journal;
                let mut label = line.label(tr, &agent, zone, detailed);
                // Les indices de piste restent ceux de la bibliothèque, même pour les descendants.
                let parent = thread.and_then(|t| t.parent_id.as_deref());
                let nested = parent.is_some_and(|id| id != root.id);
                if matches!(line.content, Content::Agent(_)) && nested {
                    if let Some(parent) = root.agents.iter().find(|a| Some(a.id.as_str()) == parent)
                    {
                        label.push_str(&format!(" · Parent · {}", agent_label(parent)));
                    } else {
                        label.push_str(" · Parent absent ou ambigu");
                    }
                }
                let mut body = None;
                let mut limit = 2;
                if matches!(
                    line.content,
                    Content::Event(Step::Message | Step::Request | Step::Answer)
                        | Content::Before
                        | Content::Technical
                ) && let Some(fact) = &e.fact
                {
                    match &fact.kind {
                        FactKind::User(text) => {
                            if line.content == Content::Before
                                && !line.disclosure.is_some_and(|(_, open)| open)
                            {
                                label = format!("Avant la période · Vous · {text}");
                            } else {
                                body = Some(text);
                            }
                            if line.content != Content::Before {
                                label = "Vous".into();
                            }
                        }
                        FactKind::Assistant { text, .. } => {
                            label = if line.content == Content::Event(Step::Answer) {
                                agent.clone()
                            } else {
                                format!("{agent} · Message intermédiaire")
                            };
                            limit = 3;
                            body = Some(text);
                        }
                        _ => {}
                    }
                }
                if e.agent.is_some()
                    && !matches!(line.content, Content::Agent(_))
                    && (body.is_none() || matches!(line.content, Content::Event(Step::Request)))
                {
                    label = format!("{agent} · {label}");
                }
                let selectable = !matches!(
                    line.content,
                    Content::Exchange { .. }
                        | Content::Messages
                        | Content::Agent(_)
                        | Content::Group { .. }
                        | Content::Before
                );
                let also_message = line.content == Content::Event(Step::Model)
                    && h.rows.get(ix + 1).is_some_and(|next| next.event == i);
                let selected = selectable && timeline.cursor == i && !also_message;
                let command = matches!(
                    line.content,
                    Content::Event(Step::Action(ActionKind::Command))
                );
                let (mark, color) = line.marker(p);
                let mut role = row().gap_1().min_w_0().h(rems(1.5));
                if body.is_some() {
                    if matches!(
                        line.content,
                        Content::Event(Step::Request) | Content::Before
                    ) {
                        role = role.child(
                            gpui_kit::component::Icon::new(gpui_kit::component::IconName::User)
                                .size(rems(0.9)),
                        );
                    } else if thread.is_none() {
                        role = role.child(brand(browser.harness, 0.9, p.text));
                    }
                }
                role = role.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .when(command, |s| {
                            s.font_family("JetBrains Mono").text_size(rems(0.875))
                        })
                        .when(body.is_some(), |s| {
                            s.font_weight(FontWeight::SEMIBOLD).text_size(rems(0.9375))
                        })
                        .child(label.clone()),
                );
                let mut content = div().w_full().min_w_0().child(role);
                let expanded = line.disclosure.is_some_and(|(_, open)| open);
                if let Some(text) = body {
                    content = content.child(
                        div()
                            .line_height(rems(1.25))
                            .w_full()
                            .min_w_0()
                            .when(!expanded, |s| {
                                s.line_clamp(limit).max_h(rems(limit as f32 * 1.25))
                            })
                            .child(text.clone()),
                    );
                }
                let mut spoken = label.clone();
                if let Some(text) = body {
                    spoken.push_str(" · ");
                    spoken.push_str(text);
                }
                if detailed && selectable {
                    let meta = metadata(e, zone, thread.unwrap_or(root).source());
                    spoken.push_str(" · ");
                    spoken.push_str(&meta);
                    content = content.child(p.note(meta).truncate());
                } else if selectable && let Some(at) = e.at {
                    spoken.push_str(" · ");
                    spoken.push_str(&time::clock(at, zone));
                }
                let id = match line.content {
                    Content::Event(Step::Model) => format!("history-model-{i}"),
                    Content::Agent(_) => format!("history-branch-{i}"),
                    Content::Messages => format!("history-messages-{i}"),
                    Content::Exchange { .. } => format!("history-block-{i}"),
                    Content::Group { .. } => format!("history-group-{i}"),
                    _ => format!("history-{i}"),
                };
                let control = |id: &str,
                               restored: Option<gpui_kit::FocusHandle>,
                               window: &mut Window,
                               cx: &mut Context<AgentReplay>| {
                    let state =
                        window.use_keyed_state(format!("focus-{key}-{id}"), cx, move |_, cx| {
                            restored.unwrap_or_else(|| cx.focus_handle().tab_stop(true))
                        });
                    let focus = state.read(cx).clone();
                    h.visible_controls.borrow_mut().push((focus.clone(), i));
                    focus
                };
                let focus = control(
                    &id,
                    selected.then(|| timeline.history_focus.clone()).flatten(),
                    window,
                    cx,
                );
                let mut item = Button::new(id)
                    .role(Role::ListBoxOption)
                    .aria_selected(selected)
                    .track_focus(&focus)
                    .accessibility_label(spoken)
                    .flex_1()
                    .min_w_0()
                    .rounded_sm()
                    .border_1()
                    .border_color(gpui_kit::transparent_black())
                    .focus_visible(move |s| s.border_color(p.focus))
                    .hover(move |s| s.bg(p.hover))
                    .child(content);
                if selectable || matches!(line.content, Content::Group { .. } | Content::Agent(_)) {
                    item = item.on_click(cx.listener(move |view, _, window, cx| {
                        let t = &mut view.current_browser().timeline;
                        if t.period().is_some() && t.period_end.is_none() {
                            t.period_end = t.selected().and_then(|e| e.at);
                        }
                        t.history_focus = selectable.then(|| focus.clone());
                        t.cursor = i;
                        t.detail = false;
                        t.history.revealed = Some(i);
                        t.history.revision += 1;
                        t.history.animated = None;
                        t.refresh_history(false);
                        if selectable {
                            act(view, Action::Open, window, cx);
                        } else {
                            window.focus(&view.detail_focus, cx);
                            view.selection_changed(cx);
                        }
                    }));
                } else if let Some((fold, open)) = line.disclosure {
                    item = item.on_click(cx.listener(move |view, _, _, cx| {
                        view.current_browser().timeline.fold_history(fold, !open);
                        cx.notify();
                    }));
                }
                let mut rail = row()
                    .w(rems(5.))
                    .flex_shrink_0()
                    .items_start()
                    .justify_between()
                    .child(div().text_color(p.muted).child(if detailed || selectable {
                        e.at.map_or_else(|| "—".into(), |at| time::clock(at, zone))
                    } else {
                        String::new()
                    }))
                    .child(
                        div()
                            .text_color(color)
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(mark),
                    );
                if selected {
                    rail = rail.child(div().text_color(p.blue).child("›"));
                }
                let mut entry = row()
                    .w_full()
                    .items_start()
                    .min_w_0()
                    .text_size(rems(0.8125))
                    .line_height(rems(1.625))
                    .when(selected, |s| s.bg(p.selected))
                    .when(!selected && timeline.hover == Some(i), |s| s.bg(p.hover))
                    .child(rail)
                    .when(
                        e.agent.is_some(),
                        |s| if nested { s.pl_2() } else { s.pl_1() },
                    )
                    .on_mouse_move(cx.listener(move |v, _, _, cx| {
                        let t = &mut v.current_browser().timeline;
                        if t.hover != Some(i) {
                            t.hover = Some(i);
                            cx.notify();
                        }
                    }));
                if let Some((fold, open)) = line
                    .disclosure
                    .filter(|(f, _)| !matches!(f, Fold::Message(_)))
                {
                    entry = entry.child(fold.button(open, &label, p, cx).track_focus(&control(
                        &fold.id(),
                        None,
                        window,
                        cx,
                    )));
                }
                entry = entry.child(item);
                if let Some((fold @ Fold::Message(_), open)) = line.disclosure
                    && body
                        .is_some_and(|s| s.chars().nth(50).is_some() || s.lines().count() > limit)
                {
                    entry = entry.child(fold.button(open, &label, p, cx).track_focus(&control(
                        &fold.id(),
                        None,
                        window,
                        cx,
                    )));
                }
                let day = e.at.map(|at| time::day(at, zone));
                let previous = ix
                    .checked_sub(1)
                    .and_then(|prev| tr.events[h.rows[prev].event].at)
                    .map(|at| time::day(at, zone));
                let mut block = div().w_full().relative().child(
                    div()
                        .absolute()
                        .left(rems(4.5))
                        .top_0()
                        .bottom_0()
                        .w_px()
                        .bg(p.line),
                );
                if day != previous
                    && previous.is_some()
                    && let Some(day) = day
                {
                    block = block.child(
                        p.note(day.clone())
                            .id(format!("history-day-{i}"))
                            .test_support()
                            .role(Role::Heading)
                            .aria_label(day),
                    );
                }
                let block = block
                    .when(
                        ix > 0 && line.content == Content::Event(Step::Request),
                        |s| s.pt_1(),
                    )
                    .child(entry);
                if !cx.reduce_motion()
                    && (selected && h.animated.is_none()
                        || line
                            .disclosure
                            .is_some_and(|(key, _)| h.animated == Some(key)))
                {
                    block
                        .with_animation(
                            format!("history-transition-{}-{i}", h.revision),
                            Animation::new(Duration::from_millis(100)),
                            |s, t| s.opacity(0.8 + 0.2 * t),
                        )
                        .into_any_element()
                } else {
                    block.into_any_element()
                }
            }),
        )
        .size_full();
        body.child(items).vertical_scrollbar(&self.scroll)
    }
}
