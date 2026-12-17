use super::{AgentReplay, Hit, LIMIT, Run, Target, excerpt};
use crate::imports::{
    Harness,
    activity::{
        Event, Nanos, Request, Track,
        narrative::{ActionKind, FactKind},
    },
};
use gpui_kit::{AppContext, Context, Focusable, Window};
use std::sync::{Arc, atomic::Ordering};

#[derive(Clone, Copy, Debug)]
pub(in crate::ui::sessions) struct Location {
    pub(super) at: Option<Nanos>,
    position: usize,
    ordinal: usize,
    track: Track,
}

impl Location {
    // Une trace de sous-agent renumérote ses indices et n’a plus de voie parente.
    pub(in crate::ui::sessions) fn matches(self, event: &Event) -> bool {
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

fn searchable(event: &Event) -> Option<(&'static str, &str)> {
    match &event.fact.as_ref()?.kind {
        FactKind::User(text) | FactKind::Assistant { text, .. } => Some(("Conversation", text)),
        FactKind::Action {
            nature,
            name,
            target,
        } => {
            let kind = match nature {
                ActionKind::Command => "Commande",
                ActionKind::Read | ActionKind::EditRequest => "Fichier",
                _ => return None,
            };
            Some((kind, target.as_ref().unwrap_or(name)))
        }
        FactKind::Error { error }
        | FactKind::Result {
            error,
            success: Some(false),
            ..
        } => Some(("Erreur", error.as_deref().unwrap_or(&event.label))),
        FactKind::Result {
            error: Some(error), ..
        } => Some(("Erreur", error)),
        _ => None,
    }
}

fn scan(
    request: Request,
    harness: Harness,
    session: usize,
    query: &str,
    remaining: usize,
) -> Option<(Vec<Hit>, bool)> {
    let token = request.cancelled.clone();
    let trace = request.read()?;
    let mut hits = Vec::new();
    for event in &trace.events {
        if token.load(Ordering::Relaxed) {
            return None;
        }
        if let Some((kind, text)) = searchable(event)
            && let Some(excerpt) = excerpt(text, query)
        {
            let location = Location {
                at: event.at,
                position: event.position,
                ordinal: event.fact.as_ref()?.ordinal,
                track: event.track,
            };
            hits.push(Hit {
                harness,
                session,
                agent: event.agent,
                target: Target::Event(kind, location),
                excerpt,
            });
            if hits.len() == remaining {
                break;
            }
        }
    }
    Some((hits, trace.partial || trace.exchanges.partial))
}

impl Run {
    pub(super) fn stopped(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }
}

impl AgentReplay {
    pub(super) fn search_content(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(search) = &mut self.search else {
            return;
        };
        let run = &mut search.run;
        window.focus(&search.input.focus_handle(cx), cx);
        if run.running() {
            run.cancelled.store(true, Ordering::Relaxed);
        } else if !run.query.is_empty() && run.content_start.is_none() && !run.stopped() {
            run.done = 0;
            run.content_start = Some(run.hits.len());
            self.read_next(cx);
        }
        cx.notify();
    }

    fn read_next(&self, cx: &mut Context<Self>) {
        let Some(search) = &self.search else { return };
        let run = &search.run;
        if !run.running() {
            return;
        }
        let (harness, session) = run.scope[run.done];
        let b = Self::browsers_for(self.all_browsers(), harness).0;
        let lib = b.library.as_ref().unwrap();
        let mut request = lib.activity_request(&lib.sessions[session]);
        let token = run.cancelled.clone();
        request.cancelled = token.clone();
        let query = run.query.clone();
        let remaining = LIMIT + run.content_start.unwrap() - run.hits.len();
        let task =
            cx.background_spawn(async move { scan(request, harness, session, &query, remaining) });
        cx.spawn(async move |view, cx| {
            let result = task.await;
            let _ = view.update(cx, |view, cx| {
                let Some(search) = &mut view.search else {
                    return;
                };
                let run = &mut search.run;
                if !Arc::ptr_eq(&token, &run.cancelled) || run.stopped() {
                    return;
                }
                run.done += 1;
                if let Some((hits, partial)) = result {
                    run.limited |= hits.len() == remaining;
                    run.hits.extend(hits);
                    run.partial |= partial;
                } else {
                    run.unavailable += 1;
                }
                cx.notify();
                view.read_next(cx);
            });
        })
        .detach();
    }
}
