use super::{
    AgentReplay, Browser, Palette, Session, Threads, agent_label, edits, models, row, statistics,
    timeline::{Timeline, duration},
};
use crate::imports::{Origin, stats::Metric};
use gpui_kit::{
    Bounds, Context, Div, Role, ScrollStrategy, TestSupportExt, canvas, div, fill, point,
    prelude::*, px, rems, size,
};
use std::collections::{BTreeSet, HashMap};

fn changed_files(thread: &Session) -> String {
    let files = thread
        .changes
        .iter()
        .map(|change| change.label.as_str())
        .collect::<BTreeSet<_>>();
    if files.is_empty() {
        return "Aucun fichier".into();
    }
    let mut names = files.iter().copied().take(4).collect::<Vec<_>>().join(", ");
    if files.len() > 4 {
        names.push_str(", …");
    }
    names
}

pub(super) fn orphan_scope(root: &Session) -> Option<String> {
    if root.origin != Origin::Agent {
        return None;
    }
    let parent = root.parent_id.as_deref().unwrap_or("inconnu");
    let scope = match root.agents.len() {
        0 => "Fil seul".into(),
        1 => "1 enfant".into(),
        n => format!("{n} descendants"),
    };
    Some(format!(
        "Orphelin · {scope} · Parent absent ou ambigu ({parent})"
    ))
}

struct Node {
    agent: Option<usize>,
    depth: usize,
    children: usize,
    folded: bool,
}

#[derive(Default)]
pub(super) struct Tree {
    nodes: Vec<Node>,
    visible: Vec<usize>,
    cumulative: bool,
    pub(super) parent: Option<Box<Timeline>>,
}

impl Tree {
    pub(super) fn new(root: &Session) -> Self {
        // Les événements et les éditions référencent les indices d’origine.
        // Seule la vue est ordonnée en profondeur, sans récursion sur le journal.
        let mut children = HashMap::<_, Vec<usize>>::new();
        for (i, agent) in root.agents.iter().enumerate() {
            if let Some(parent) = &agent.parent_id {
                children.entry(parent).or_default().push(i);
            }
        }
        let mut nodes = Vec::new();
        let mut stack = vec![(None, 0)];
        while let Some((agent, depth)) = stack.pop() {
            let thread = agent.map_or(root, |i: usize| &root.agents[i]);
            let ids = children.remove(&thread.id).unwrap_or_default();
            nodes.push(Node {
                agent,
                depth,
                children: ids.len(),
                folded: false,
            });
            stack.extend(ids.into_iter().rev().map(|i| (Some(i), depth + 1)));
        }
        Self {
            visible: (0..nodes.len()).collect(),
            nodes,
            ..Default::default()
        }
    }

    pub(super) fn agent(&self, row: usize) -> Option<usize> {
        self.nodes.get(*self.visible.get(row)?)?.agent
    }

    pub(super) fn position(&self, agent: Option<usize>) -> usize {
        self.visible
            .iter()
            .position(|&i| self.nodes[i].agent == agent)
            .unwrap_or_default()
    }

    fn branch(&self, index: usize) -> &[Node] {
        let depth = self.nodes[index].depth;
        let rest = &self.nodes[index + 1..];
        let count = rest.iter().take_while(|node| node.depth > depth).count();
        &self.nodes[index..=index + count]
    }

    fn scope(&self, index: usize) -> &[Node] {
        if self.cumulative {
            self.branch(index)
        } else {
            std::slice::from_ref(&self.nodes[index])
        }
    }

    fn mode(&self) -> &'static str {
        if self.cumulative { "Cumul" } else { "Fil seul" }
    }

    fn tokens(&self, root: &Session, scope: &[Node]) -> String {
        match tokens_for(scope.iter().map(|n| n.thread(root))) {
            Some(total) => format_amount(total, "tokens"),
            None if self.cumulative => "Cumul de tokens indéterminé".to_owned(),
            None => "Tokens propres indéterminés".to_owned(),
        }
    }

    fn toggle(&self, id: &'static str, cx: &Context<AgentReplay>, p: Palette) -> impl IntoElement {
        p.button(
            id,
            if self.cumulative { "Fil seul" } else { "Cumul" },
            cx,
            |v, _| {
                let tree = &mut v.current_browser().tree;
                tree.cumulative = !tree.cumulative;
            },
        )
        .tooltip("Inclure ou exclure les descendants")
    }

    fn fold(&mut self, row: usize, folded: bool) {
        let index = self.visible[row];
        let node = &mut self.nodes[index];
        if node.children == 0 || node.folded == folded {
            return;
        }
        node.folded = folded;
        self.visible.clear();
        let mut i = 0;
        while i < self.nodes.len() {
            self.visible.push(i);
            i += if self.nodes[i].folded {
                self.branch(i).len()
            } else {
                1
            };
        }
    }

    pub(super) fn key(&mut self, row: usize, key: &str) -> bool {
        match key {
            "left" | "right" => self.fold(row, key == "left"),
            "c" => self.cumulative = !self.cumulative,
            _ => return false,
        }
        true
    }
}

impl Node {
    fn thread<'a>(&self, root: &'a Session) -> &'a Session {
        self.agent.map_or(root, |i| &root.agents[i])
    }

    fn name(&self, root: &Session) -> String {
        if self.agent.is_none() && root.origin != Origin::Agent {
            "Fil principal".into()
        } else {
            agent_label(self.thread(root))
        }
    }
}

pub(super) fn tokens_for<'a>(threads: impl Iterator<Item = &'a Session>) -> Option<Metric> {
    let mut total = Metric::default();
    for thread in threads {
        let stats = &thread.stats;
        // Un total d’invocation exporté peut englober les agents appelés.
        if stats.ambiguous_usage {
            return None;
        }
        total.partial |= stats.incomplete;
        accumulate(&mut total, stats.input)?;
        accumulate(&mut total, stats.output)?;
    }
    Some(total)
}

fn accumulate(total: &mut Metric, metric: Metric) -> Option<()> {
    total.partial |= metric.partial || metric.value.is_none();
    if let Some(value) = metric.value {
        total.value = Some(value.checked_add(total.value.unwrap_or(0))?);
    }
    Some(())
}

fn amount(mut metrics: impl Iterator<Item = Metric>, unit: &str) -> String {
    let mut total = Metric::default();
    if metrics
        .try_for_each(|m| accumulate(&mut total, m))
        .is_none()
    {
        return format!("{unit} indéterminés");
    }
    format_amount(total, unit)
}

fn format_amount(total: Metric, unit: &str) -> String {
    match total.value {
        Some(n) => {
            let unit = if n == 1 {
                unit.trim_end_matches('s')
            } else {
                unit
            };
            let suffix = if total.partial { " (partiel)" } else { "" };
            format!("{n} {unit}{suffix}")
        }
        None => format!("— {unit}"),
    }
}

impl Browser {
    pub(super) fn open_agents(&mut self) {
        let Some(root) = self
            .library
            .as_ref()
            .and_then(|lib| lib.sessions.get(self.session))
        else {
            return;
        };
        self.tree = Tree::new(root);
        self.comparison.choosing = false;
        self.timeline.in_diff = false;
        self.section = 3;
        self.cursor = self.tree.position(self.timeline.selected_agent());
        self.detail_scroll
            .scroll_to_item(self.cursor, ScrollStrategy::Nearest);
    }

    pub(super) fn open_thread(&mut self, ix: usize) {
        self.cursor = ix;
        self.agent = self.tree.agent(ix);
        self.tree.cumulative = false;
        if self.agent.is_some() {
            self.parent_change = self.change;
            self.change = 0;
            if self.timeline.trace().is_some() {
                self.tree.parent = Some(Box::new(std::mem::take(&mut self.timeline)));
            }
        }
        self.comparison = statistics::Comparison::default();
        self.section = 0;
    }

    pub(super) fn thread_header(
        &self,
        root: &Session,
        cx: &Context<AgentReplay>,
        p: Palette,
    ) -> Div {
        let Some(index) = self
            .tree
            .nodes
            .iter()
            .position(|node| node.agent == self.agent)
        else {
            return div();
        };
        let scope = self.tree.scope(index);
        let tokens = self.tree.tokens(root, scope);
        let mode = self.tree.mode();
        let count = if scope.len() > 1 {
            format!(" ({} fils)", scope.len())
        } else {
            String::new()
        };
        row()
            .gap_2()
            .child(p.status("thread-tokens", format!("{mode}{count} · {tokens}")))
            .child(self.tree.toggle("thread-total", cx, p))
    }

    pub(super) fn back_to_agents(&mut self) {
        let agent = self.agent.take();
        if let Some(parent) = self.tree.parent.take() {
            self.timeline = *parent;
        }
        if self.tree.nodes.is_empty() {
            self.open_agents();
        }
        self.section = 3;
        self.cursor = self.tree.position(agent);
        self.comparison = statistics::Comparison::default();
        self.change = self.parent_change;
        self.detail_scroll
            .scroll_to_item(self.cursor, ScrollStrategy::Nearest);
    }

    pub(super) fn agents(
        &self,
        root: &Session,
        view: &AgentReplay,
        cx: &Context<AgentReplay>,
        p: Palette,
    ) -> Div {
        let times = match self.timeline.trace() {
            Some(tr) => {
                let sum = tr
                    .lanes
                    .values()
                    .filter_map(|lane| lane.active)
                    .reduce(|a, b| a + b);
                let partial = if tr.partial { " · partiel" } else { "" };
                format!(
                    "Union {} · Cumul des fils {}{partial}",
                    duration(tr.active()),
                    duration(sum)
                )
            }
            None => self.timeline.lane_status().into(),
        };
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(
                row()
                    .px_4()
                    .pb_1()
                    .justify_between()
                    .child(p.note(format!("{} · UTC", root.source())))
                    .child(p.note(self.timeline.axis_label())),
            )
            .child(Threads::Agents.render(view, self.tree.visible.len(), cx))
            .child(self.agent_measures(root, times, cx, p))
    }

    fn agent_measures(
        &self,
        root: &Session,
        times: String,
        cx: &Context<AgentReplay>,
        p: Palette,
    ) -> Div {
        let index = self.tree.visible[self.cursor];
        let node = &self.tree.nodes[index];
        let scope = self.tree.scope(index);
        let names = scope
            .iter()
            .map(|n| n.name(root))
            .collect::<Vec<_>>()
            .join(", ");
        let mode = self.tree.mode();
        let metrics = || scope.iter().map(|n| n.thread(root).stats.measures());
        // Le rapprochement des journaux, appels et spans a déjà eu lieu à l’import.
        let tokens = self.tree.tokens(root, scope);
        let calls = amount(metrics().map(|m| m[4]), "appels");
        let errors = amount(metrics().map(|m| m[5]), "erreurs");
        let folded = node.folded;
        div()
            .px_4()
            .py_1()
            .flex_shrink_0()
            .border_t_1()
            .border_color(p.line)
            .child(
                row()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(p.status("agents-scope", format!("{mode} · {names}"))),
                    )
                    .when(node.children > 0, |bar| {
                        bar.child(
                            p.button(
                                "agents-fold",
                                if folded { "Déplier" } else { "Replier" },
                                cx,
                                move |v, _| {
                                    let b = v.current_browser();
                                    b.tree.fold(b.cursor, !folded);
                                },
                            )
                            .tooltip("Replier ou déplier la branche (← / →)"),
                        )
                    })
                    .child(self.tree.toggle("agents-total", cx, p)),
            )
            .child(p.status("agents-measures", format!("{tokens} · {calls} · {errors}")))
            .child(p.status("agents-duration", format!("Session · {times}")))
    }

    pub(super) fn agent_row<'a>(
        &self,
        root: &'a Session,
        ix: usize,
        p: Palette,
        zone: &jiff::tz::TimeZone,
    ) -> Option<(&'a Session, String, Div)> {
        let node = self.tree.nodes.get(*self.tree.visible.get(ix)?)?;
        let thread = node.thread(root);
        let label = node.name(root);
        let action = if node.agent.is_some() || root.origin == Origin::Agent {
            format!("Ouvrir le sous-agent {label} · {}", thread.id)
        } else {
            format!("Ouvrir le fil principal · {}", thread.id)
        };
        let model = if thread.models.is_empty() {
            "Modèle non renseigné".into()
        } else {
            models(thread)
        };
        let files = changed_files(thread);
        let edits = edits(thread.changes.len());
        let tokens = statistics::format_metric(thread.stats.consumed_tokens(), false);
        let system = thread.systems.label();
        let action = format!("{action} · {model} · {files} · {tokens} tokens · {edits} · {system}");
        let lane = self
            .timeline
            .trace()
            .and_then(|tr| tr.lanes.get(&node.agent));
        let span = lane.and_then(|l| l.bounds.as_ref());
        let interval = span.map_or_else(
            || "Sans date".into(),
            |span| {
                let a = crate::ui::time::precise(span.start, zone);
                let b = crate::ui::time::precise(span.end, zone);
                if a.get(..10) == b.get(..10) {
                    format!("{} – {}", &a[11..], &b[11..])
                } else {
                    format!("{a} – {b}")
                }
            },
        );
        let active = duration(lane.and_then(|l| l.active));
        let partial = if lane.is_some_and(|l| l.partial) {
            " · partiel"
        } else {
            ""
        };
        let children = match node.children {
            0 => String::new(),
            1 => " · 1 enfant".to_owned(),
            n => format!(" · {n} enfants"),
        };
        let arrow = if node.children == 0 {
            ""
        } else if node.folded {
            "▸ "
        } else {
            "▾ "
        };
        let title = format!("{arrow}{label}{children}");
        let description = format!("{title} · {interval} · Actif {active}{partial}");
        let ranges = lane.map_or_else(Vec::new, |lane| self.timeline.lane_segments(&lane.work));
        let cursor = self.timeline.lane_cursor();
        let track = div()
            .id(format!("agent-track-{}", thread.id))
            .test_support()
            .role(Role::Region)
            .aria_label(description)
            .h_4()
            .flex_1()
            .min_w_0()
            .bg(p.panel)
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _| {
                        let x = |f: f32| bounds.left() + (bounds.size.width - px(2.)) * f;
                        let h = bounds.size.height;
                        for (a, b) in ranges {
                            window.paint_quad(fill(
                                Bounds::new(
                                    point(x(a), bounds.top() + h * 0.25),
                                    size((x(b) - x(a)).max(px(2.)), h * 0.5),
                                ),
                                p.muted,
                            ));
                        }
                        if let Some(at) = cursor.filter(|x| (0. ..=1.).contains(x)) {
                            window.paint_quad(fill(
                                Bounds::new(point(x(at), bounds.top()), size(px(2.), h)),
                                p.focus,
                            ));
                        }
                    },
                )
                .size_full(),
            );
        let content = row()
            .h(rems(3.75))
            .px_2()
            .gap_3()
            .child(
                div()
                    .w(rems(13.))
                    .flex_shrink_0()
                    .pl(rems(node.depth.min(6) as f32 * 0.75))
                    .child(
                        div()
                            .truncate()
                            .child(title)
                            .id(format!("agent-name-{ix}"))
                            .test_support(),
                    )
                    .child(
                        p.note(model)
                            .truncate()
                            .id(format!("agent-model-{ix}"))
                            .test_support(),
                    )
                    .child(p.note(interval).truncate()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        row().gap_2().child(track).child(
                            p.note(format!(
                                "{active}{}",
                                if partial.is_empty() { "" } else { " *" }
                            ))
                            .w(rems(7.))
                            .text_right()
                            .truncate(),
                        ),
                    )
                    .child(
                        row()
                            .gap_2()
                            .child(p.note(files).min_w_0().flex_1().truncate())
                            .child(p.note(system).flex_shrink_0()),
                    )
                    .child(
                        row()
                            .gap_2()
                            .child(
                                p.note(format!("{tokens} tokens"))
                                    .flex_1()
                                    .min_w_0()
                                    .truncate(),
                            )
                            .child(p.note(edits).flex_shrink_0()),
                    ),
            );
        Some((thread, action, content))
    }
}
