mod render;
pub(super) use render::{description, summary};

use super::{Timeline, Trace};
use crate::imports::activity::{
    exchanges::{Group, Step},
    narrative::{ActionKind, FactKind},
};
use gpui_kit::{FocusHandle, ListAlignment, ListOffset, ListState, Window, px};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    ops::Range,
};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) enum Fold {
    Agent(usize),
    Exchange(usize, bool),
    Group(usize),
    Category(usize),
    Messages(usize),
    Message(usize),
}

#[derive(PartialEq, Eq, Debug)]
enum Content {
    Event(Step),
    Before,
    Technical,
    Messages,
    Agent(usize),
    Exchange {
        groups: usize,
        edits: usize,
        categories: Vec<(Step, usize)>,
    },
    Group {
        step: Step,
        count: usize,
        files: Option<usize>,
    },
}

#[derive(PartialEq, Eq, Debug)]
struct Line {
    event: usize,
    order: usize,
    content: Content,
    disclosure: Option<(Fold, bool)>,
}

impl Line {
    fn new(event: usize, content: Content) -> Self {
        Self {
            event,
            order: event,
            content,
            disclosure: None,
        }
    }

    fn fold(mut self, key: Fold, open: bool) -> Self {
        self.disclosure = Some((key, open));
        self
    }
}

pub(super) struct History {
    rows: Vec<Line>,
    pub(super) detailed: bool,
    visible_controls: RefCell<Vec<(FocusHandle, usize)>>,
    choices: HashMap<Fold, bool>,
    pub(super) journal: bool,
    pub(super) revealed: Option<usize>,
    scroll: ListState,
    pub(super) revision: usize,
    animated: Option<Fold>,
}

impl Default for History {
    fn default() -> Self {
        Self {
            rows: Vec::new(),
            detailed: false,
            visible_controls: RefCell::default(),
            choices: HashMap::new(),
            journal: false,
            revealed: None,
            scroll: ListState::new(0, ListAlignment::Top, px(0.)),
            revision: 0,
            animated: None,
        }
    }
}

#[derive(Default)]
struct Counts {
    groups: usize,
    edits: usize,
    categories: Vec<(Step, usize)>,
    messages: bool,
    reveal: bool,
    block_shown: bool,
    messages_shown: bool,
    reveal_messages: bool,
}

fn within(items: &[usize], range: &Range<usize>) -> Range<usize> {
    items.partition_point(|i| *i < range.start)..items.partition_point(|i| *i < range.end)
}

// Une catégorie réunit des occurrences, sans supposer qu’il s’agit de la même opération.
// Les groupes d’origine gardent leur ordre pour la vue détaillée et le curseur.
fn categories(tr: &Trace, groups: &[Group], range: &Range<usize>) -> Vec<Group> {
    let mut result = Vec::<Group>::new();
    let mut positions = HashMap::<usize, Vec<(Step, usize)>>::new();
    let blocked = |i: usize| {
        matches!(
            tr.events[i].fact.as_deref().map(|f| &f.kind),
            Some(FactKind::Result { blocked: true, .. })
        )
    };
    for g in groups {
        let items = &g.items[within(&g.items, range)];
        let Some(&first) = items.first() else {
            continue;
        };
        if matches!(g.step, Step::Action(_)) || g.step == Step::Failure && !blocked(first) {
            let entries = positions.entry(g.exchange).or_default();
            if let Some((_, index)) = entries.iter().find(|(step, _)| *step == g.step) {
                result[*index].items.extend_from_slice(items);
                continue;
            }
            entries.push((g.step, result.len()));
        }
        result.push(Group {
            step: g.step,
            exchange: g.exchange,
            request: g.request,
            items: items.to_vec(),
        });
    }
    result
}

fn read_files(tr: &Trace, items: &[usize]) -> Option<usize> {
    let mut files = HashSet::new();
    for &i in items {
        let FactKind::Action {
            nature: ActionKind::Read,
            target: Some(path),
            ..
        } = &tr.events[i].fact.as_ref()?.kind
        else {
            return None;
        };
        files.insert(path);
    }
    Some(files.len())
}

fn group_counts(
    groups: &[Group],
    range: &Range<usize>,
    selected: Option<usize>,
    detailed: bool,
) -> HashMap<usize, Counts> {
    let mut counts = HashMap::<usize, Counts>::with_capacity(groups.len().min(4096));
    for g in groups {
        if !matches!(g.step, Step::Action(_) | Step::Message) {
            continue;
        }
        let items = &g.items[within(&g.items, range)];
        if items.is_empty() {
            continue;
        }
        let count = counts.entry(g.exchange).or_default();
        if matches!(g.step, Step::Action(_)) {
            count.groups += 1;
            if !detailed {
                count.categories.push((g.step, items.len()));
            }
            if g.step == Step::Action(ActionKind::Edit) {
                count.edits += items.len();
            }
        }
        count.messages |= g.step == Step::Message;
        count.reveal_messages |= g.step == Step::Message && selected == items.first().copied();
        count.reveal |= selected.is_some_and(|i| items.binary_search(&i).is_ok());
    }
    counts
}

impl History {
    fn branches(
        &self,
        tr: &Trace,
        range: Range<usize>,
        selected: Option<usize>,
        rows: &mut Vec<Line>,
    ) -> HashSet<usize> {
        let mut lanes = HashMap::<usize, (usize, usize)>::new();
        if !tr.lanes.is_empty() {
            for i in range {
                let e = &tr.events[i];
                if let Some(agent) = e.agent {
                    lanes.entry(agent).or_insert((i, 0)).1 +=
                        usize::from(e.track == crate::imports::activity::Track::Error);
                }
            }
        }
        let mut opened = HashSet::new();
        for (agent, (i, errors)) in lanes {
            let key = Fold::Agent(agent);
            let open = self.choices.get(&key) == Some(&true)
                || selected.is_some_and(|n| tr.events[n].agent == Some(agent));
            if open {
                opened.insert(agent);
            }
            rows.push(Line::new(i, Content::Agent(errors)).fold(key, open));
        }
        opened
    }

    // La liste virtualisée recrée uniquement les contrôles visibles à chaque trame.
    pub(super) fn keyboard_preview(&self, window: &Window) -> Option<usize> {
        self.visible_controls
            .borrow_mut()
            .drain(..)
            .find(|(focus, _)| focus.is_focused(window))
            .map(|(_, i)| i)
    }

    pub(super) fn empty(&self) -> bool {
        self.rows.is_empty()
    }

    fn lines(&self, tr: &Trace, range: Range<usize>) -> Vec<Line> {
        if self.journal {
            return range.map(|i| Line::new(i, Content::Technical)).collect();
        }
        let selected = self.revealed.filter(|i| range.contains(i));
        let groups = &tr.exchanges.groups;
        let groups = &groups[groups.partition_point(|g| *g.items.last().unwrap() < range.start)
            ..groups.partition_point(|g| g.items[0] < range.end)];
        let simple;
        let groups = if self.detailed {
            groups
        } else {
            simple = categories(tr, groups, &range);
            &simple
        };
        let mut counts = group_counts(groups, &range, selected, self.detailed);
        let mut rows = Vec::with_capacity(groups.len());
        let opened = self.branches(tr, range.clone(), selected, &mut rows);
        let choice = |key, default| self.choices.get(&key).copied().unwrap_or(default);
        let mut exchanges = HashSet::new();
        for g in groups {
            let items = &g.items[within(&g.items, &range)];
            let Some(&first) = items.first() else {
                continue;
            };
            let e = &tr.events[first];
            if !self.detailed && g.step == Step::Pause && selected != Some(first) {
                continue;
            }
            if e.agent.is_some_and(|a| !opened.contains(&a))
                && !matches!(g.step, Step::Failure | Step::Compaction | Step::Model)
            {
                continue;
            }
            if let Some(request) = g.request.filter(|&i| i < range.start)
                && exchanges.insert(g.exchange)
            {
                let key = Fold::Message(request);
                rows.push(Line::new(request, Content::Before).fold(key, choice(key, false)));
            }
            if matches!(g.step, Step::Action(_) | Step::Message) {
                let count = counts.get_mut(&g.exchange).unwrap();
                let key = Fold::Exchange(g.exchange, self.detailed);
                let manual = self.choices.get(&key).copied();
                let single = !self.detailed && count.groups == 1 && !count.messages;
                let open = count.reveal
                    || manual.unwrap_or(self.detailed && (1..5).contains(&count.groups));
                if !count.block_shown
                    && !single
                    && (!self.detailed
                        || g.request.is_some_and(|i| range.contains(&i))
                        || manual.is_some()
                        || count.groups >= 5
                        || count.messages)
                {
                    count.block_shown = true;
                    rows.push(
                        Line::new(
                            first,
                            Content::Exchange {
                                groups: count.groups,
                                edits: count.edits,
                                categories: std::mem::take(&mut count.categories),
                            },
                        )
                        .fold(key, open),
                    );
                }
                if !single && !open {
                    continue;
                }
                if g.step == Step::Message
                    && count.groups > 0
                    && (!self.detailed || count.groups < 5)
                {
                    let key = Fold::Messages(g.exchange);
                    let show = choice(key, false) || count.reveal_messages;
                    if !count.messages_shown {
                        count.messages_shown = true;
                        rows.push(Line::new(first, Content::Messages).fold(key, show));
                    }
                    if !show {
                        continue;
                    }
                }
            }
            if items.len() > 1 {
                let key = if self.detailed {
                    Fold::Group(g.items[0])
                } else {
                    Fold::Category(first)
                };
                let open =
                    choice(key, false) || selected.is_some_and(|i| items.binary_search(&i).is_ok());
                rows.push(
                    Line::new(
                        first,
                        Content::Group {
                            step: g.step,
                            count: items.len(),
                            files: read_files(tr, items),
                        },
                    )
                    .fold(key, open),
                );
                if !open {
                    continue;
                }
            }
            for &i in items {
                let mut line = Line::new(i, Content::Event(g.step));
                // Les sous-agents et le curseur ne doivent pas disperser une catégorie dépliée.
                if !self.detailed {
                    line.order = first;
                }
                if matches!(g.step, Step::Request | Step::Answer | Step::Message) {
                    let key = Fold::Message(i);
                    line = line.fold(key, choice(key, false));
                }
                rows.push(line);
            }
        }
        if let Some(i) = selected
            && !rows
                .iter()
                .any(|r| r.event == i && matches!(r.content, Content::Event(_)))
        {
            rows.push(Line::new(i, Content::Technical));
        }
        if !tr.lanes.is_empty() || selected.is_some() {
            rows.sort_by_key(|r| r.order);
        }
        rows
    }
}

impl Timeline {
    fn history_range(&self, tr: &Trace) -> Range<usize> {
        let mut range = self.visible(tr);
        if let Some(period) = self.period() {
            let at = |t| tr.events[..tr.dated].partition_point(|e| e.at.unwrap() < t);
            range.start = range.start.max(at(period.bounds.start));
            range.end = range.end.min(at(period.bounds.end)).max(range.start);
        }
        range
    }

    pub(super) fn refresh_history(&mut self, scroll: bool) {
        let Some(tr) = self.trace.as_ref() else {
            return;
        };
        let range = self.history_range(tr);
        let h = &mut self.history;
        let rows = h.lines(tr, range);
        if rows != h.rows {
            let top = h.scroll.logical_scroll_top();
            let before = h.rows.get(top.item_ix);
            h.scroll.reset(rows.len());
            if let Some(old) = before
                && let Some(item_ix) = rows.iter().position(|r| {
                    r.event == old.event
                        && std::mem::discriminant(&r.content)
                            == std::mem::discriminant(&old.content)
                })
            {
                h.scroll.scroll_to(ListOffset { item_ix, ..top });
            }
            h.rows = rows;
        }
        if scroll
            && let Some(item_ix) = h.rows.iter().rposition(|r| {
                r.event == self.cursor
                    && matches!(r.content, Content::Event(_) | Content::Technical)
            })
        {
            if h.scroll.bounds_for_item(item_ix).is_some() {
                h.scroll.scroll_to_reveal_item(item_ix);
            } else {
                let preceding = item_ix.checked_sub(1).filter(|&prev| {
                    matches!(
                        h.rows[prev].content,
                        Content::Group { .. } | Content::Messages | Content::Before
                    )
                });
                h.scroll.scroll_to(ListOffset {
                    item_ix: preceding.unwrap_or(item_ix),
                    offset_in_item: px(0.),
                });
            }
        }
    }

    pub(super) fn fold_history(&mut self, key: Fold, open: bool) {
        let h = &mut self.history;
        h.choices.insert(key, open);
        h.animated = Some(key);
        h.revision += 1;
        if !open && !matches!(key, Fold::Message(_)) {
            h.revealed = None;
        }
        let uncover = open
            && !h.rows.iter().any(|r| {
                r.event == self.cursor
                    && matches!(r.content, Content::Event(_) | Content::Technical)
            });
        self.refresh_history(uncover);
    }

    pub(super) fn reveal(&mut self) {
        self.history.revealed = Some(self.cursor);
        self.history.animated = None;
        self.history.revision += 1;
        self.refresh_history(true);
    }

    pub(super) fn toggle_journal(&mut self) {
        self.history.journal = !self.history.journal;
        self.reveal();
    }
}
