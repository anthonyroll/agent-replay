#[cfg(test)]
mod tests;

mod clock;
pub(crate) mod context;
pub(crate) mod contributions;
pub(crate) mod corrections;
pub(crate) mod exchanges;
mod formats;
pub(crate) mod narrative;
pub(crate) mod optimization;

use super::{
    Library, Session,
    index::{Kind, Source},
    sources::read_lines,
    time,
};
use clock::{Clock, Span, Thread};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    io::{BufReader, Read},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

// Nanosecondes UTC. Les deux côtés d'une rupture partagent une abscisse,
// jamais une identité ni une date.
pub(crate) type Nanos = i128;
const SECOND: Nanos = 1_000_000_000;

fn timestamp(s: &str) -> Option<Nanos> {
    let (secs, nanos) = time::parse_instant(s)?;
    Some(Nanos::from(secs) * SECOND + Nanos::from(nanos))
}

pub(crate) fn date(at: Nanos) -> String {
    let value = time::from_unix(at.div_euclid(SECOND) as i64, at.rem_euclid(SECOND) as u32)
        .unwrap_or_default();
    value
        .trim_end_matches('Z')
        .trim_end_matches('0')
        .trim_end_matches('.')
        .replace('T', " ")
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Track {
    Context,
    Turn,
    Compaction,
    Error,
    Edit,
    Tool,
    Skill,
    Mcp,
    Agent,
    Other,
    Break,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Edge {
    TurnStart,
    TurnEnd,
    ToolStart,
    ToolEnd,
    WaitStart,
    WaitEnd,
}

struct Sample {
    track: Track,
    label: String,
    edge: Option<(Edge, String)>,
    context: Option<Box<context::Reading>>,
}

impl Sample {
    fn new(track: Track, label: impl Into<String>) -> Self {
        Self {
            track,
            label: label.into(),
            edge: None,
            context: None,
        }
    }

    fn edge(mut self, edge: Edge, id: Option<&str>) -> Self {
        self.edge = Some((edge, id.unwrap_or_default().into()));
        self
    }

    fn context(mut self, reading: context::Reading) -> Self {
        self.context = Some(Box::new(reading));
        self
    }
}

pub(crate) struct Event {
    pub fact: Option<Box<narrative::Fact>>,
    pub at: Option<Nanos>,
    pub position: usize,
    pub agent: Option<usize>,
    pub track: Track,
    pub label: String,
    pub context: Option<Box<context::Reading>>,
    pub rupture: bool,
    reread: bool,
    contributions: std::ops::Range<usize>,
    pub edit: Option<usize>,
    pub axis: Nanos,
    pub span: Option<Span>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Location {
    pub at: Option<Nanos>,
    pub position: usize,
    ordinal: usize,
    track: Track,
}

impl Location {
    pub(crate) fn exported(self) -> bool {
        self.ordinal == usize::MAX
    }

    pub(crate) fn of(event: &Event) -> Option<Self> {
        Some(Self {
            at: event.at,
            position: event.position,
            ordinal: event.fact.as_ref()?.ordinal,
            track: event.track,
        })
    }

    // La trace d’un sous-agent renumérote ses indices et n’a plus de voie parente.
    pub(crate) fn matches(self, event: &Event) -> bool {
        event.agent.is_none()
            && event.at == self.at
            && event.position == self.position
            && event.track == self.track
            && event
                .fact
                .as_ref()
                .is_some_and(|f| f.ordinal == self.ordinal)
    }
}

#[cfg(test)]
impl Event {
    pub fn stamp(&self) -> String {
        self.at
            .map(date)
            .unwrap_or_else(|| format!("Sans date · n° {}", self.position))
    }
}

#[derive(Default)]
pub(crate) struct Details {
    pub tools: Option<Nanos>,
    pub waits: Option<Nanos>,
    pub first_edit: Option<Nanos>,
    pub rereads: Option<u64>,
    pub peak_limit: Option<u64>,
}

#[derive(Default)]
pub(crate) struct Trace {
    pub corrections: corrections::Review,
    missing_records: bool,
    pub exchanges: exchanges::Exchanges,
    pub details: Details,
    pub events: Vec<Event>,
    pub partial: bool,
    pub breaks: Vec<Span>,
    pub lanes: BTreeMap<Option<usize>, Lane>,
    work: Vec<Span>,
    totals: Vec<Nanos>,
    pub first: Nanos,
    pub last: Nanos,
    pub tracks: [Vec<usize>; Track::Break as usize + 1],
    pub dated: usize,
    histories: BTreeMap<Option<usize>, context::History>,
    evidence: Vec<(contributions::Category, contributions::Volume)>,
}

#[derive(Default)]
pub(crate) struct Lane {
    pub work: Vec<Span>,
    pub active: Option<Nanos>,
    pub partial: bool,
    pub bounds: Option<Span>,
}

#[derive(Debug)]
pub(crate) struct Period {
    pub bounds: Span,
    pub active: Option<Nanos>,
    pub compactions: usize,
    pub edits: usize,
    pub errors: usize,
}

impl Trace {
    pub fn period(&self, bounds: Span) -> Period {
        let count = |track: Track| {
            let events = &self.tracks[track as usize];
            let before = |t| events.partition_point(|&i| self.events[i].at.unwrap() < t);
            before(bounds.end) - before(bounds.start)
        };
        let active = self.work_before(bounds.end) - self.work_before(bounds.start);
        Period {
            active: (!self.work.is_empty() && (!self.partial || active > 0)).then_some(active),
            compactions: count(Track::Compaction),
            edits: count(Track::Edit),
            errors: count(Track::Error),
            bounds,
        }
    }

    pub fn elapsed(&self) -> Nanos {
        self.last - self.first
    }

    pub fn active(&self) -> Option<Nanos> {
        self.totals.last().copied()
    }

    fn work_before(&self, at: Nanos) -> Nanos {
        let i = self.work.partition_point(|s| s.start < at);
        if i == 0 {
            return 0;
        }
        self.totals[i - 1] - (self.work[i - 1].end - at).max(0)
    }

    fn finish(mut self, mut clock: Clock, input: corrections::Input) -> Self {
        let duration = |spans: Vec<Span>| {
            clock::union(spans)
                .iter()
                .map(|s| s.end - s.start)
                .reduce(|a, b| a + b)
        };
        self.details.tools = duration(std::mem::take(&mut clock.tools));
        self.details.waits = duration(std::mem::take(&mut clock.waits));
        for lane in self.lanes.values_mut() {
            lane.work = clock::union(std::mem::take(&mut lane.work));
            lane.active = lane
                .work
                .iter()
                .map(|s| s.end - s.start)
                .reduce(|a, b| a + b);
        }
        clock.finish();
        self.work = clock.work;
        let mut total = 0;
        for span in &self.work {
            total += span.end - span.start;
            self.totals.push(total);
        }
        self.partial |= clock.partial || self.events.iter().any(|e| e.at.is_none());
        self.breaks = clock.breaks;
        for pause in &self.breaks {
            self.events.push(Event {
                fact: None,
                at: Some(pause.start),
                position: 0,
                agent: None,
                track: Track::Break,
                label: format!("Pause · {} → {}", date(pause.start), date(pause.end)),
                rupture: false,
                reread: false,
                contributions: 0..0,
                context: None,
                edit: None,
                axis: 0,
                span: Some(pause.clone()),
            });
        }
        // Tri stable à date égale. Les événements non datés restent consultables
        // par leur position dans le fil, sans leur attribuer une heure fictive.
        self.events
            .sort_by_key(|e| (e.at.is_none(), e.at, e.track != Track::Break));
        self.first = self.events.first().and_then(|e| e.at).unwrap_or_default();
        let mut removed = 0;
        let mut pauses = self.breaks.iter().peekable();
        let mut first_own = None;
        for (i, event) in self.events.iter_mut().enumerate() {
            if event.agent.is_none() && event.reread {
                *self.details.rereads.get_or_insert(0) += 1;
            }
            let Some(at) = event.at else {
                if let Some(lane) = self.lanes.get_mut(&event.agent) {
                    lane.partial = true;
                }
                continue;
            };
            self.dated += 1;
            if event.track != Track::Break
                && let Some(lane) = self.lanes.get_mut(&event.agent)
            {
                lane.bounds.get_or_insert(at..at).end = at;
            }
            self.tracks[event.track as usize].push(i);
            if event.agent.is_some() {
                self.tracks[Track::Agent as usize].push(i);
            }
            let history = self.histories.entry(event.agent).or_default();
            if event.agent.is_none() && event.track != Track::Break {
                let start = *first_own.get_or_insert(at);
                if event.edit.is_some() {
                    self.details.first_edit.get_or_insert(at - start);
                }
                if let Some(reading) = &event.context
                    && (Some(reading.tokens) > history.peak
                        || Some(reading.tokens) == history.peak
                            && self.details.peak_limit.is_none())
                {
                    self.details.peak_limit = reading.limit;
                }
            }
            history.record(i, event);
            self.last = at;
            while let Some(pause) = pauses.next_if(|p| p.end <= at) {
                removed += pause.end - pause.start;
            }
            event.axis = pauses.peek().map_or(at, |p| at.min(p.start)) - removed - self.first;
        }
        self.exchanges = exchanges::Exchanges::read(&self.events);
        self.corrections = input.finish(&self);
        for event in &mut self.events {
            if let Some(fact) = &mut event.fact {
                fact.operation = None;
            }
        }
        self
    }
}

#[derive(Default)]
struct Stream {
    edits: BTreeMap<usize, Vec<Event>>,
    agent: Option<usize>,
    position: usize,
    clock: Thread,
    decoder: formats::Decoder,
    story: narrative::Story,
    finished: HashSet<String>,
    compactions: HashMap<usize, (Option<u64>, Option<u64>)>,
    model: Option<String>,
    pending_cut: bool,
    pending_reads: HashMap<String, String>,
    read_paths: HashSet<String>,
}

struct Journal {
    source: Source,
    threads: HashMap<String, Stream>,
}

#[derive(Default)]
pub(crate) struct Request {
    profile: Option<corrections::Profile>,
    journals: BTreeMap<usize, Journal>,
    exported: HashMap<(String, Option<String>), Option<usize>>,
    trace: Trace,
    pub cancelled: Arc<AtomicBool>,
}

impl Library {
    pub(crate) fn same_activity(&self, before: &Session, other: &Self, after: &Session) -> bool {
        let same = |a: &Session, b: &Session| {
            a.id == b.id
                && a.origin == b.origin
                && a.parent_id == b.parent_id
                && a.journal.and_then(|i| self.files.get(i))
                    == b.journal.and_then(|i| other.files.get(i))
        };
        let exports = |source: &&Source| source.kind == Kind::Export;
        (!(before.otel || after.otel)
            || self
                .files
                .iter()
                .filter(exports)
                .eq(other.files.iter().filter(exports)))
            && same(before, after)
            && before.agents.len() == after.agents.len()
            && before
                .agents
                .iter()
                .zip(&after.agents)
                .all(|(a, b)| same(a, b))
    }

    pub(crate) fn activity_request(&self, session: &Session) -> Request {
        self.thread_activity_request(session, &session.id)
    }

    pub(crate) fn thread_activity_request(&self, session: &Session, conversation: &str) -> Request {
        self.request(session, conversation, false)
    }

    pub(crate) fn extension_request(&self, session: &Session, conversation: &str) -> Request {
        self.request(session, conversation, true)
    }

    fn request(&self, session: &Session, conversation: &str, supplement: bool) -> Request {
        let mut request = Request::default();
        for (i, thread) in std::iter::once(session).chain(&session.agents).enumerate() {
            let agent = i.checked_sub(1);
            request.trace.missing_records |= thread.stats.incomplete;
            if !session.agents.is_empty() {
                request.trace.lanes.entry(agent).or_default().partial =
                    thread.journal.is_none() || thread.stats.incomplete;
            }
            if thread.otel && (thread.journal.is_none() || supplement) {
                let child = (thread.id != conversation).then(|| thread.id.clone());
                request
                    .exported
                    .insert((conversation.to_owned(), child), agent);
            }
            let Some(file) = thread.journal else {
                request.trace.partial = true;
                continue;
            };
            let journal = request.journals.entry(file).or_insert_with(|| Journal {
                source: self.files[file].clone(),
                threads: HashMap::new(),
            });
            let id = if journal.source.kind == Kind::Copilot && thread.parent_id.is_some() {
                thread.id.clone()
            } else {
                String::new()
            };
            let mut stream = Stream {
                agent,
                compactions: thread
                    .stats
                    .compactions
                    .iter()
                    .map(|c| {
                        (
                            c.position,
                            (c.before, c.after.filter(|_| c.status == "Terminé")),
                        )
                    })
                    .collect(),
                ..Default::default()
            };
            stream.story.collect_signals = supplement;
            for (edit, change) in thread.changes.iter().enumerate() {
                stream
                    .edits
                    .entry(change.context.position)
                    .or_default()
                    .push(Event {
                        fact: change.call_id().map(|id| {
                            Box::new(narrative::Fact {
                                signals: Vec::new(),
                                ordinal: 0,
                                kind: narrative::FactKind::Technical,
                                turn: None,
                                operation: None,
                                technical_type: change.context.tool.clone(),
                                technical_id: Some(id.to_owned()),
                                model: None,
                            })
                        }),
                        at: change.context.timestamp.as_deref().and_then(timestamp),
                        position: change.context.position,
                        agent,
                        track: Track::Edit,
                        label: format!("Édition · {}", change.label),
                        rupture: false,
                        reread: false,
                        contributions: 0..0,
                        context: None,
                        edit: Some(edit),
                        axis: 0,
                        span: None,
                    });
            }
            journal.threads.insert(id, stream);
        }
        // Un fil natif reste prioritaire si un export décrit les mêmes appels.
        if !request.exported.is_empty() {
            for (file, source) in self
                .files
                .iter()
                .enumerate()
                .filter(|(_, s)| s.kind == Kind::Export)
            {
                request.journals.insert(
                    file,
                    Journal {
                        source: source.clone(),
                        threads: HashMap::new(),
                    },
                );
            }
        }
        request
    }
}

impl Request {
    pub fn with_hooks(mut self, profile: Option<corrections::Profile>) -> Self {
        self.profile = profile;
        self
    }

    pub fn read(mut self) -> Option<Trace> {
        let mut hooks = corrections::Input::open(self.profile.take());
        let mut clock = Clock::default();
        let mut spans = super::otel::Reader::detailed();
        for journal in self.journals.values_mut() {
            let source = &journal.source;
            let file = source.open_unchanged()?;
            let size = file.metadata().ok()?.len();
            let mut input = file.take(size);
            let mut ids = HashSet::new();
            let skipped = read_lines(BufReader::new(&mut input), 0, |event, _| {
                if self.cancelled.load(Ordering::Relaxed) {
                    return false;
                }
                if source.kind == Kind::Export {
                    spans.push(event);
                    return true;
                }
                let id = if source.kind == Kind::Copilot {
                    if let Some(key) = event["id"].as_str()
                        && !ids.insert(key.to_owned())
                    {
                        return true;
                    }
                    event["agentId"].as_str().unwrap_or_default()
                } else {
                    ""
                };
                if let Some(stream) = journal.threads.get_mut(id) {
                    if source.kind == Kind::Claude {
                        hooks.capture(stream.agent, stream.position + 1, event);
                    }
                    stream.push(source.kind, event, &mut self.trace);
                }
                true
            })
            .ok()?;
            #[cfg(test)]
            crate::ui::measurement::record_bytes(size - input.limit());
            if self.cancelled.load(Ordering::Relaxed) {
                return None;
            }
            self.trace.partial |= skipped != 0;
            self.trace.missing_records |= skipped != 0;
            for stream in journal.threads.drain().map(|(_, s)| s) {
                if !stream.edits.is_empty() {
                    self.trace.partial = true;
                    self.trace
                        .events
                        .extend(stream.edits.into_values().flatten());
                }
                if let Some(lane) = self.trace.lanes.get_mut(&stream.agent) {
                    let mut own = Clock::default();
                    stream.clock.finish(&mut own);
                    lane.partial |= own.partial || skipped != 0;
                    clock.partial |= own.partial;
                    clock.breaks.extend(own.breaks);
                    clock.work.extend_from_slice(&own.work);
                    if stream.agent.is_none() {
                        clock.tools.extend(own.tools);
                        clock.waits.extend(own.waits);
                    }
                    lane.work = own.work;
                } else {
                    stream.clock.finish(&mut clock);
                }
            }
        }
        // Même règle que Statistics::supplement. Un appel sans clé commune
        // ne prouve pas une invocation supplémentaire sur un fil déjà documenté.
        let mut native_calls = HashMap::new();
        let mut exported_calls = HashSet::new();
        let mut native = HashSet::new();
        let mut unidentified = HashSet::new();
        if !self.exported.is_empty() {
            for (index, event) in self.trace.events.iter().enumerate() {
                let Some(fact) = &event.fact else { continue };
                if let Some(optimization::Signal::Start(_, identified)) = fact.signals.first() {
                    native.insert(event.agent);
                    if *identified && let Some(id) = &fact.technical_id {
                        native_calls.insert((event.agent, id.clone()), index);
                    } else {
                        unidentified.insert(event.agent);
                    }
                }
            }
        }
        let mut position = 0;
        spans.activity(|root, child, start, end, track, id, mut signal| {
            position += 1;
            let Some(&agent) = self.exported.get(&(root.into(), child.map(str::to_owned))) else {
                return;
            };
            if native.contains(&agent) && signal.is_none() {
                return;
            }
            let start = start.and_then(timestamp);
            let end = end.and_then(timestamp);
            let span = start.zip(end).filter(|(a, b)| a <= b).map(|(a, b)| a..b);
            if let Some(id) = id {
                let key = (agent, id.to_owned());
                if let Some(&index) = native_calls.get(&key) {
                    let fact = self.trace.events[index].fact.as_mut().unwrap();
                    let millis = span
                        .as_ref()
                        .and_then(|s| u64::try_from((s.end - s.start) / 1_000_000).ok())
                        .filter(|&ms| ms > 0);
                    if let Some(extra) = signal.and_then(|s| fact.signals[0].supplement(s, millis))
                    {
                        if fact.signals.len() == 1 {
                            fact.signals.push(extra);
                        }
                    } else {
                        self.trace.missing_records = true;
                    }
                    return;
                }
                if !exported_calls.insert(key) {
                    return;
                }
            }
            if native.contains(&agent) && (id.is_none() || unidentified.contains(&agent)) {
                self.trace.missing_records = true;
                return;
            }
            if agent.is_none() && track == Track::Tool {
                clock.tools.extend(span.clone());
            }
            clock.work.extend(span.clone());
            if let Some(lane) = self.trace.lanes.get_mut(&agent) {
                lane.work.extend(span.clone());
            }
            for (at, label, kind) in [(start, "Début", track), (end, "Fin", Track::Other)] {
                self.trace.events.push(Event {
                    fact: signal.take().map(|signal| {
                        Box::new(narrative::Fact {
                            signals: vec![signal],
                            ordinal: usize::MAX,
                            kind: narrative::FactKind::Technical,
                            turn: None,
                            operation: None,
                            technical_type: None,
                            technical_id: None,
                            model: None,
                        })
                    }),
                    at,
                    position,
                    agent,
                    track: kind,
                    label: format!("{label} de l’opération OTel"),
                    rupture: kind == Track::Compaction,
                    reread: false,
                    contributions: 0..0,
                    context: None,
                    edit: None,
                    axis: 0,
                    span: span.clone(),
                });
            }
        });
        let trace = self.trace.finish(clock, hooks);
        self.journals
            .values()
            .all(|j| j.source.unchanged())
            .then_some(trace)
    }
}

impl Stream {
    fn push(&mut self, kind: Kind, event: &Value, trace: &mut Trace) {
        self.position += 1;
        let at = [
            &event["timestamp"],
            &event["payload"]["timestamp"],
            &event["data"]["timestamp"],
            &event["data"]["startTime"],
            &event["created_at"],
        ]
        .into_iter()
        .find_map(|value| value.as_str().and_then(timestamp));
        let samples = if kind == Kind::Copilot {
            vec![copilot(event)]
        } else {
            self.decoder.decode(kind, event)
        };
        let model_changed = self.model_changed(kind, event);
        self.pending_cut |= model_changed;
        for (ordinal, mut sample) in samples.into_iter().enumerate() {
            // L’import a déjà rapproché début, fin et notifications redondantes.
            // Garder les autres lignes consultables sans recompter l’opération.
            if sample.track == Track::Compaction {
                if let Some(&(before, after)) = self.compactions.get(&self.position) {
                    if at.is_some()
                        && let Some(n) = before
                    {
                        let history = trace.histories.entry(self.agent).or_default();
                        history.peak = history.peak.max(Some(n));
                    }
                    self.pending_cut = true;
                    sample.context = after.map(|tokens| {
                        Box::new(context::Reading {
                            tokens,
                            ..Default::default()
                        })
                    });
                } else {
                    sample.track = Track::Other;
                }
            }
            let mut span = None;
            let fact = self
                .story
                .observe(kind, event, &sample, ordinal, model_changed);
            if matches!(
                fact.as_deref().map(|f| &f.kind),
                Some(narrative::FactKind::Result {
                    success: Some(false),
                    ..
                })
            ) {
                sample.track = Track::Error;
            }
            let mut reread = false;
            if let Some((edge, id)) = &mut sample.edge {
                let edge = *edge;
                if edge == Edge::ToolEnd && !id.is_empty() && !self.finished.insert(id.clone()) {
                    continue;
                }
                if kind == Kind::Copilot && !id.is_empty() {
                    reread = self.observe_read(edge, id, &event["data"]);
                    if reread {
                        sample.label = "Relecture confirmée · view".into();
                    }
                }
                span = self.clock.observe(edge, std::mem::take(id), at);
            }
            let first = trace.evidence.len();
            contributions::collect(kind, event, &sample, &mut trace.evidence);
            trace.events.push(Event {
                fact,
                at,
                position: self.position,
                agent: self.agent,
                track: sample.track,
                label: sample
                    .label
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(128)
                    .collect(),
                context: sample.context,
                rupture: self.pending_cut,
                reread,
                contributions: first..trace.evidence.len(),
                edit: None,
                axis: 0,
                span,
            });
            if at.is_some() {
                self.pending_cut = false;
            }
        }
        // À instant égal, l'édition suit son appel avant la ligne du fil suivant.
        if let Some(edits) = self.edits.remove(&self.position) {
            trace.events.extend(edits);
        }
    }
}

fn copilot(event: &Value) -> Sample {
    use Track::*;
    let data = &event["data"];
    let turn = data["turnId"].as_str();
    let tool = data["toolCallId"].as_str();
    let wait = data["requestId"].as_str();
    match event["type"].as_str().unwrap_or_default() {
        "session.start" => Sample::new(Other, "Début de session"),
        "session.model_change" => Sample::new(Other, "Changement de modèle"),
        "user.message" => Sample::new(Other, "Message utilisateur"),
        "assistant.message" => Sample::new(Other, "Message de l’assistant"),
        "session.mcp_server_tools_loaded" => Sample::new(Mcp, "Définitions MCP chargées"),
        "assistant.turn_start" => Sample::new(Turn, "Début du tour").edge(Edge::TurnStart, turn),
        "assistant.turn_end" => Sample::new(Turn, "Fin du tour").edge(Edge::TurnEnd, turn),
        "permission.requested" => {
            Sample::new(Turn, "Validation demandée").edge(Edge::WaitStart, wait)
        }
        "permission.completed" => Sample::new(Turn, "Validation reçue").edge(Edge::WaitEnd, wait),
        "tool.execution_start" => {
            let name = data["toolName"].as_str().unwrap_or("Outil");
            let server = data["mcpConfigServerName"]
                .as_str()
                .or_else(|| data["mcpServerName"].as_str());
            match server {
                Some(server) => Sample::new(Mcp, format!("MCP · {server}/{name}")),
                None => Sample::new(Tool, format!("Outil · {name}")),
            }
            .edge(Edge::ToolStart, tool)
        }
        "tool.execution_complete" => {
            if data["success"] == false {
                Sample::new(Error, "Échec de l’outil")
            } else {
                Sample::new(Tool, "Fin de l’outil")
            }
        }
        .edge(Edge::ToolEnd, tool),
        "session.usage_info" if data["currentTokens"].is_u64() => {
            let tokens = data["currentTokens"].as_u64().unwrap();
            let mut reading = context::Reading::new(tokens, &data["tokenLimit"]);
            reading.initial = data["isInitial"] == true;
            reading.parts = [
                "systemTokens",
                "conversationTokens",
                "toolDefinitionsTokens",
            ]
            .map(|field| data[field].as_u64());
            Sample::new(Context, format!("Contexte · {tokens} tokens")).context(reading)
        }
        "skill.invoked" => Sample::new(
            Skill,
            format!("Skill · {}", data["name"].as_str().unwrap_or("inconnu")),
        ),
        "hook.start" | "hook.end" => {
            let start = event["type"] == "hook.start";
            let edge = if start {
                Edge::ToolStart
            } else {
                Edge::ToolEnd
            };
            Sample::new(
                Tool,
                if start {
                    "Début du hook"
                } else {
                    "Fin du hook"
                },
            )
            .edge(edge, data["hookInvocationId"].as_str())
        }
        "session.compaction_start" => Sample::new(Compaction, "Début du compactage"),
        "session.compaction_complete" => Sample::new(Compaction, "Compactage"),
        "session.error" => Sample::new(Error, "Erreur de session"),
        "assistant.usage" => Sample::new(Other, "Consommation du tour"),
        _ => Sample::new(Other, "Événement Copilot"),
    }
}
