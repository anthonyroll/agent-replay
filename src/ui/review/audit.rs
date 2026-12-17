use super::{AgentReplay, Rule, RuleBook, Session, source, status_label};
use crate::{imports::Change, model::local::Review};

pub(super) fn evidence(
    book: &RuleBook,
    rule: &Rule,
    edit: &Change,
    review: &Review<'_>,
    reasons: Vec<String>,
) -> String {
    let event = if edit.context.at_call {
        "Appel"
    } else {
        "Confirmation"
    };
    let mut details = vec![
        format!(
            "{event} {} · Événement {} · Snapshot {}",
            edit.call_id().unwrap_or("sans identifiant"),
            edit.context.position,
            review.snapshot.unwrap_or("inconnu")
        ),
        format!(
            "Document lu · {} caractères, dont {} pour cette règle. Version historique inconnue.",
            book.characters,
            rule.text.chars().count()
        ),
    ];
    if let Some(at) = &edit.context.timestamp {
        details.push(format!("Instant du journal · {at}"));
    }
    if !review.report_lines.is_empty() {
        let lines = review
            .report_lines
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>();
        details.push(format!(
            "Preuves de cette règle dans le rapport · lignes {}",
            lines.join(", ")
        ));
    }
    if edit.partial {
        details.push("Diff partiel · Seuls les fragments disponibles sont examinés.".into());
    }
    details.extend(reasons);
    for check in &review.history {
        details.push(format!(
            "Historique · Édition {} · Événement {} · {} · {} · {}",
            check.edit,
            check.event,
            check.snapshot,
            check.id,
            status_label(&check.status)
        ));
    }
    details.join("\n")
}

pub(super) fn recurrences(
    view: &AgentReplay,
    book: &RuleBook,
    rule: &Rule,
    session: &Session,
    selected: usize,
    review: &Review<'_>,
) -> String {
    let harness = view.browsers().0.harness;
    let Some(project) = view.review_project(harness, session) else {
        return "Projet inconnu · Récidives indéterminées".into();
    };
    let until = session.changes[selected].context.timestamp.as_deref();
    let mut citations = Vec::new();
    let mut collect = |harness, thread: &Session, result: &Review<'_>| {
        for violation in &result.violations {
            let edit = &thread.changes[violation.index];
            // Entre fils, seul un instant strictement antérieur établit l'ordre.
            if !std::ptr::eq(thread, session)
                && edit
                    .context
                    .timestamp
                    .as_deref()
                    .zip(until)
                    .is_none_or(|(at, end)| at >= end)
            {
                continue;
            }
            citations.push(format!(
                "{} · Fil {} · Événement {} · {} · {}",
                source(harness, thread),
                thread.id,
                edit.context.position,
                violation.snapshot,
                violation.justification
            ));
        }
    };
    collect(harness, session, review);
    let threads = book.violation_threads(rule);
    if until.is_some() && !threads.is_empty() {
        for browser in view.all_browsers() {
            let Some(library) = &browser.library else {
                continue;
            };
            for thread in library
                .sessions
                .iter()
                .flat_map(|s| std::iter::once(s).chain(&s.agents))
            {
                if std::ptr::eq(thread, session)
                    || !threads.contains(thread.id.as_str())
                    || view.review_project(browser.harness, thread) != Some(project)
                {
                    continue;
                }
                if let Some(last) = thread.changes.len().checked_sub(1) {
                    let other = book.review(rule, browser.harness, thread, last);
                    collect(browser.harness, thread, &other);
                }
            }
        }
    }
    let count = citations.len().saturating_sub(1);
    let mut text = format!("Projet {project} · Récidives documentées · {count}");
    for citation in citations {
        text.push('\n');
        text.push_str(&citation);
    }
    text
}
