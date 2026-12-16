use super::{Edge, Event, Kind, Stream, Trace, Track};
use serde_json::Value;

#[derive(Default)]
pub(crate) struct Reading {
    pub tokens: u64,
    pub limit: Option<u64>,
    pub parts: [Option<u64>; 3],
    pub initial: bool,
}

impl Reading {
    pub(super) fn new(tokens: u64, limit: &Value) -> Self {
        Self {
            tokens,
            limit: limit.as_u64().filter(|n| *n > 0 && *n >= tokens),
            ..Default::default()
        }
    }

    pub fn remainder(&self) -> Option<u64> {
        self.parts
            .iter()
            .flatten()
            .try_fold(self.tokens, |left, n| left.checked_sub(*n))
    }
}

#[derive(Default)]
pub(crate) struct History {
    pub samples: Vec<usize>,
    pub(super) contributions: Vec<usize>,
    cuts: Vec<usize>,
    pub peak: Option<u64>,
    pub initial: Option<usize>,
    compactions: Vec<usize>,
    errors: Vec<usize>,
    rereads: Vec<usize>,
    edits: Vec<usize>,
}

impl History {
    pub(super) fn record(&mut self, i: usize, event: &Event) {
        match event.track {
            Track::Compaction => self.compactions.push(i),
            Track::Error => self.errors.push(i),
            Track::Edit => self.edits.push(i),
            _ => {}
        }
        if !event.contributions.is_empty() {
            self.contributions.push(i);
        }
        if event.reread {
            self.rereads.push(i);
        }
        if event.rupture {
            self.cuts.push(i);
        }
        if let Some(reading) = &event.context {
            if reading.initial && self.samples.is_empty() && self.cuts.is_empty() {
                self.initial = Some(i);
            }
            self.samples.push(i);
            self.peak = self.peak.max(Some(reading.tokens));
        }
    }

    pub fn segment_start(&self, cursor: usize) -> usize {
        let end = self.cuts.partition_point(|&i| i <= cursor);
        self.cuts[..end].last().copied().unwrap_or_default()
    }

    pub fn next_compaction(&self, cursor: usize) -> Option<usize> {
        let next = self.compactions.partition_point(|&i| i <= cursor);
        self.compactions
            .get(next)
            .or(self.compactions.first())
            .copied()
            .filter(|&i| i != cursor)
    }

    pub fn around(&self, cursor: usize) -> Option<Around> {
        let marker = self.compactions.binary_search(&cursor).ok()?;
        let left = self.compactions[..marker].last().map_or(0, |i| i + 1);
        let right = self
            .compactions
            .get(marker + 1)
            .copied()
            .unwrap_or(usize::MAX);
        let counts = |events: &[usize]| {
            let before = |bound| events.partition_point(|&i| i < bound);
            [
                before(cursor) - before(left),
                before(right) - before(cursor + 1),
            ]
        };
        let edit = self.edits.partition_point(|&i| i <= cursor);
        let cut = self.cuts.partition_point(|&i| i <= cursor);
        let start = self.samples.partition_point(|&i| i < cursor);
        let before = self.samples[..start]
            .last()
            .copied()
            .filter(|&i| i >= self.segment_start(cursor.saturating_sub(1)));
        let after = self
            .samples
            .get(start)
            .copied()
            .filter(|i| self.cuts.get(cut).is_none_or(|next| i < next));
        Some(Around {
            before,
            after,
            errors: counts(&self.errors),
            rereads: counts(&self.rereads),
            edit: self.edits.get(edit).copied().filter(|&i| i < right),
        })
    }
}

pub(crate) struct Around {
    pub before: Option<usize>,
    pub after: Option<usize>,
    pub errors: [usize; 2],
    pub rereads: [usize; 2],
    pub edit: Option<usize>,
}

impl Stream {
    // On compare les chemins du journal en mémoire, sans les résoudre ni les ouvrir.
    pub(super) fn observe_read(&mut self, edge: Edge, id: &str, data: &Value) -> bool {
        if edge == Edge::ToolStart
            && data["toolName"] == "view"
            && let Some(path) = data["arguments"]["path"].as_str().filter(|s| !s.is_empty())
        {
            self.pending_reads.insert(id.to_owned(), path.to_owned());
        }
        edge == Edge::ToolEnd
            && self
                .pending_reads
                .remove(id)
                .is_some_and(|path| data["success"] == true && !self.read_paths.insert(path))
    }

    pub(super) fn model_changed(&mut self, kind: Kind, event: &Value) -> bool {
        let data = &event["data"];
        let change = kind == Kind::Copilot && event["type"] == "session.model_change";
        let model = match kind {
            Kind::Copilot if change => &data["newModel"],
            Kind::Copilot if event["type"] == "session.start" => &data["selectedModel"],
            Kind::Copilot => &data["model"],
            Kind::Codex => event["payload"].get("model").unwrap_or(&event["model"]),
            Kind::Claude => &event["message"]["model"],
            _ => &event["model"],
        };
        let Some(model) = model.as_str().filter(|s| !s.is_empty()) else {
            return change;
        };
        let changed = self.model.as_deref().is_some_and(|old| old != model);
        if changed || self.model.is_none() {
            self.model = Some(model.to_owned());
        }
        change || changed
    }
}

impl Trace {
    pub fn history(&self, agent: Option<usize>) -> Option<&History> {
        self.histories.get(&agent)
    }

    pub(super) fn reading_index(&self, cursor: usize) -> Option<usize> {
        let event = self.events.get(cursor)?;
        event.at?;
        let history = self.history(event.agent)?;
        let samples = &history.samples;
        let end = samples.partition_point(|&i| i <= cursor);
        let i = *samples[..end].last()?;
        if i < history.segment_start(cursor) {
            return None;
        }
        Some(i)
    }

    pub fn reading(&self, cursor: usize) -> Option<(&Event, &Reading)> {
        let source = &self.events[self.reading_index(cursor)?];
        Some((source, source.context.as_deref()?))
    }
}
