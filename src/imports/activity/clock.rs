use super::{Edge, Nanos};
use std::{collections::HashMap, ops::Range};

pub(super) type Span = Range<Nanos>;

#[derive(Default)]
pub(super) struct Thread {
    pending: HashMap<(Edge, String), Option<Nanos>>,
    turns: Vec<Span>,
    tools: Vec<Span>,
    waits: Vec<Span>,
    partial: bool,
    uncertain_wait: bool,
}

impl Thread {
    pub fn observe(&mut self, edge: Edge, id: String, at: Option<Nanos>) -> Option<Span> {
        use Edge::*;
        // Les tours séquentiels du flux CLI peuvent être anonymes. Sans
        // identifiant, deux outils simultanés ne sont pas appariables.
        if id.is_empty() && !matches!(edge, TurnStart | TurnEnd) {
            self.partial = true;
            self.uncertain_wait |= matches!(edge, WaitStart | WaitEnd);
            return None;
        }
        let start = match edge {
            TurnEnd => TurnStart,
            ToolEnd => ToolStart,
            WaitEnd => WaitStart,
            _ => {
                self.pending
                    .entry((edge, id))
                    .and_modify(|previous| {
                        // Un appel peut aussi être annoncé par le flux des items.
                        if edge == ToolStart {
                            *previous = previous.or(at);
                        } else {
                            self.partial = true;
                            self.uncertain_wait |= edge == WaitStart;
                            *previous = None;
                        }
                    })
                    .or_insert(at);
                return None;
            }
        };
        let open = self.pending.remove(&(start, id));
        let Some((a, b)) = open.flatten().zip(at).filter(|(a, b)| a <= b) else {
            self.partial = true;
            self.uncertain_wait |= start == WaitStart;
            return None;
        };
        match start {
            TurnStart => self.turns.push(a..b),
            ToolStart => self.tools.push(a..b),
            _ => self.waits.push(a..b),
        }
        Some(a..b)
    }

    pub fn finish(self, clock: &mut Clock) {
        let turns = union(self.turns);
        let waits = union(self.waits);
        let uncertain =
            self.uncertain_wait || self.pending.keys().any(|(e, _)| *e == Edge::WaitStart);
        clock.partial |= self.partial || !self.pending.is_empty() || turns.is_empty();
        // Une validation mal bornée empêche d'attribuer la durée du tour.
        // Les outils datés restent des preuves indépendantes.
        if !uncertain {
            clock.work.extend(without(&turns, &waits));
        }
        clock.work.extend(self.tools.iter().cloned());
        clock.tools.extend(self.tools);
        clock.waits.extend(waits.iter().cloned());
        clock.breaks.extend(waits);
        if !self.pending.keys().any(|(e, _)| *e == Edge::TurnStart) {
            clock
                .breaks
                .extend(turns.windows(2).map(|p| p[0].end..p[1].start));
        }
    }
}

#[derive(Default)]
pub(super) struct Clock {
    pub work: Vec<Span>,
    pub breaks: Vec<Span>,
    pub tools: Vec<Span>,
    pub waits: Vec<Span>,
    pub partial: bool,
}

impl Clock {
    pub fn finish(&mut self) {
        self.work = union(std::mem::take(&mut self.work));
        self.breaks = without(&union(std::mem::take(&mut self.breaks)), &self.work);
    }
}

pub(super) fn union(mut spans: Vec<Span>) -> Vec<Span> {
    spans.sort_unstable_by_key(|s| s.start);
    let mut result: Vec<Span> = Vec::new();
    for span in spans {
        if let Some(last) = result.last_mut()
            && span.start <= last.end
        {
            last.end = last.end.max(span.end);
        } else {
            result.push(span);
        }
    }
    result
}

// Deux suites disjointes et triées. Une attente peut traverser plusieurs tours.
fn without(spans: &[Span], cuts: &[Span]) -> Vec<Span> {
    let mut result = Vec::new();
    let mut i = 0;
    for span in spans {
        let mut start = span.start;
        while i < cuts.len() && cuts[i].end <= start {
            i += 1;
        }
        for cut in &cuts[i..] {
            if cut.start >= span.end {
                break;
            }
            if start < cut.start {
                result.push(start..cut.start);
            }
            start = start.max(cut.end);
        }
        if start < span.end {
            result.push(start..span.end);
        }
    }
    result
}
