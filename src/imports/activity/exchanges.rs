use super::{
    Event, Track,
    narrative::{ActionKind, FactKind},
};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Step {
    Request,
    Answer,
    Message,
    Action(ActionKind),
    Failure,
    Recovery,
    Compaction,
    Model,
    Pause,
}

#[derive(Debug)]
pub(crate) struct Group {
    pub step: Step,
    pub exchange: usize,
    pub request: Option<usize>,
    pub items: Vec<usize>,
}

#[derive(Default)]
pub(crate) struct Exchanges {
    pub partial: bool,
    pub groups: Vec<Group>,
    pub calls: HashMap<usize, usize>,
    pub recoveries: HashMap<usize, usize>,
    pub comparable: HashSet<usize>,
}

#[derive(Default)]
struct Thread<'a> {
    request: Option<usize>,
    exchange: Option<usize>,
    turn: Option<&'a str>,
    answer: Option<usize>,
}

impl Exchanges {
    pub(super) fn read(events: &[Event]) -> Self {
        use FactKind::*;
        let mut history = Self::default();
        let mut threads = HashMap::new();
        let mut pending = HashMap::new();
        let mut failures = HashMap::<_, Vec<usize>>::new();
        let edits: HashSet<_> = events
            .iter()
            .filter(|e| e.edit.is_some())
            .filter_map(|e| Some((e.agent, e.fact.as_ref()?.technical_id.as_deref()?)))
            .collect();
        // L'ordre du journal établit le rattachement, même si la date manque.
        // L'indice de la trace reste la seule identité présentée au curseur.
        let mut order: Vec<_> = (0..events.len()).collect();
        order.sort_by_key(|&i| (events[i].agent, events[i].position));
        let mut steps = vec![None; events.len()];
        for i in order {
            let e = &events[i];
            let thread = threads.entry(e.agent).or_insert_with(Thread::default);
            let fact = e.fact.as_deref();
            let kind = fact.map(|f| &f.kind);
            let call = fact
                .and_then(|f| f.technical_id.as_deref())
                .map(|id| (e.agent, id));
            let turn = fact.and_then(|f| f.turn.as_deref());
            if e.track == Track::Error {
                thread.answer = None;
            }
            if matches!(kind, Some(MissingRequest)) {
                *thread = Thread::default();
                history.partial = true;
                continue;
            } else if matches!(kind, Some(User(_))) {
                thread.request = Some(i);
                thread.exchange = Some(i);
                thread.turn = turn;
                thread.answer = None;
            } else if !matches!(kind, Some(Result { .. }))
                && (matches!(kind, Some(TurnStart)) || turn.is_some())
            {
                if thread.turn.is_some() && thread.turn != turn {
                    *thread = Thread::default();
                }
                thread.turn = turn;
            }
            if matches!(kind, Some(TurnEnd)) {
                if let Some(message) = thread.answer {
                    steps[message] = Some((Step::Answer, thread.exchange.unwrap(), thread.request));
                }
                *thread = Thread::default();
                continue;
            }
            let step = match kind {
                Some(User(_)) => Step::Request,
                Some(Assistant {
                    final_attested,
                    can_end_turn,
                    ..
                }) => {
                    thread.answer =
                        (*can_end_turn && thread.turn.is_some() && thread.request.is_some())
                            .then_some(i);
                    if *final_attested {
                        Step::Answer
                    } else {
                        Step::Message
                    }
                }
                Some(Action { nature, .. }) => {
                    thread.answer = None;
                    if let Some(key) = call {
                        pending.insert(key, (i, *thread.exchange.get_or_insert(i), thread.request));
                        if edits.contains(&key) {
                            continue;
                        }
                    }
                    Step::Action(*nature)
                }
                Some(Result {
                    success, blocked, ..
                }) => {
                    let failed = *blocked || *success == Some(false);
                    // Un résultat peut arriver après la demande suivante.
                    let start = call.and_then(|key| pending.remove(&key));
                    let (exchange, request) = start.map_or_else(
                        || (thread.exchange.unwrap_or(i), thread.request),
                        |(_, exchange, request)| (exchange, request),
                    );
                    let operation = fact
                        .and_then(|f| f.operation.as_deref())
                        .map(|op| (e.agent, exchange, op));
                    let mut recovered = false;
                    if let Some(key) = operation
                        && let Some((begin, _, _)) = start
                    {
                        if request.is_some() || turn.is_some() {
                            history.comparable.insert(i);
                        }
                        if *success == Some(true)
                            && let Some(previous) = failures.get_mut(&key)
                        {
                            previous.retain(|&failure| {
                                // Deux opérations simultanées ne sont pas des tentatives successives.
                                if events[failure].position >= events[begin].position {
                                    return true;
                                }
                                recovered = true;
                                if history.comparable.contains(&failure)
                                    && history.comparable.contains(&i)
                                {
                                    history.recoveries.insert(failure, i);
                                }
                                false
                            });
                        } else if failed {
                            failures.entry(key).or_default().push(i);
                        }
                    }
                    if let Some((start, _, _)) = start {
                        history.calls.insert(i, start);
                        if failed || recovered {
                            steps[start] = None;
                        }
                    }
                    let result = if failed {
                        Step::Failure
                    } else if recovered {
                        Step::Recovery
                    } else {
                        continue;
                    };
                    history.partial |= request.is_none() && e.agent.is_none();
                    steps[i] = Some((result, exchange, request));
                    continue;
                }
                Some(ModelChange) => Step::Model,
                None if e.track == Track::Tool => Step::Action(ActionKind::Other),
                _ if e.track == Track::Edit => Step::Action(ActionKind::Edit),
                _ if e.track == Track::Compaction => Step::Compaction,
                _ if e.track == Track::Break => Step::Pause,
                _ if e.track == Track::Error => Step::Failure,
                _ if fact.is_some_and(|f| f.model.is_some()) => Step::Model,
                _ => continue,
            };
            if step == Step::Pause {
                steps[i] = Some((step, i, None));
                continue;
            }
            if thread.request.is_none() && e.agent.is_none() {
                history.partial = true;
            }
            steps[i] = Some((step, *thread.exchange.get_or_insert(i), thread.request));
        }
        for (i, entry) in steps.into_iter().enumerate() {
            // Une ligne peut attester à la fois un changement de modèle et un message.
            if events[i].fact.as_ref().is_some_and(|f| f.model.is_some())
                && !matches!(entry, Some((Step::Model, ..)))
            {
                history.groups.push(Group {
                    step: Step::Model,
                    exchange: entry.map_or(i, |(_, exchange, _)| exchange),
                    request: entry.and_then(|(_, _, request)| request),
                    items: vec![i],
                });
            }
            let Some((step, exchange, request)) = entry else {
                continue;
            };
            if let Some(last) = history.groups.last_mut()
                && last.step == step
                && last.exchange == exchange
                && (matches!(step, Step::Action(n) if n != ActionKind::Other)
                    || step == Step::Failure && same_failure(&events[last.items[0]], &events[i]))
            {
                last.items.push(i);
            } else {
                history.groups.push(Group {
                    step,
                    exchange,
                    request,
                    items: vec![i],
                });
            }
        }
        history
    }
}

fn same_failure(a: &Event, b: &Event) -> bool {
    fn identity(event: &Event) -> Option<(&str, &str)> {
        let fact = event.fact.as_deref()?;
        let FactKind::Result {
            error: Some(message),
            ..
        } = &fact.kind
        else {
            return None;
        };
        Some((fact.operation.as_deref()?, message))
    }
    identity(a).is_some_and(|key| Some(key) == identity(b))
}
