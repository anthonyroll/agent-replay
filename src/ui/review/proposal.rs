use gpui_kit::{Context, Div, Entity, Window, component::input::InputState, div, prelude::*};

use super::{AgentReplay, Palette, field, heading, reader, row};
use crate::model::local::{Method, Proposal, Rule};

pub(super) fn description(rule: &Rule) -> String {
    let proposals = rule
        .proposals()
        .map(|proposal| {
            let method = match proposal.method {
                Method::Test => "Test",
                Method::Lint => "Règle de lint",
                Method::StaticAnalysis => "Analyse statique",
                Method::Ci => "Étape de CI",
            };
            format!(
                "{method} · {} ({})\nCritère · {}\nExemple conforme · {}\nViolation · {}",
                proposal.tool,
                proposal.id,
                proposal.criterion,
                proposal.example,
                proposal.violation
            )
        })
        .collect::<Vec<_>>();
    if !proposals.is_empty() {
        proposals.join("\n\n")
    } else if rule.is_domain_boundary() {
        "Analyse statique · Interdire les imports de l’infrastructure depuis le domaine.\nExemple conforme · Injecter le protocole OrderRepository du domaine.\nViolation · Importer directement le stockage SQLite.".into()
    } else {
        "À apprécier · Précisez le critère observable, un exemple conforme et une violation.".into()
    }
}

const METHODS: [(Method, &str); 4] = [
    (Method::Test, "Test"),
    (Method::Lint, "Lint"),
    (Method::StaticAnalysis, "Analyse statique"),
    (Method::Ci, "CI"),
];

const FIELDS: [(&str, &str); 5] = [
    ("proposal-id", "Identifiant"),
    ("proposal-tool", "Outil du projet"),
    ("proposal-criterion", "Critère observable"),
    ("proposal-example", "Exemple conforme"),
    ("proposal-violation", "Violation"),
];

pub(super) struct Draft {
    method: usize,
    fields: [Entity<InputState>; 5],
    error: Option<&'static str>,
}

impl Draft {
    pub(super) fn new(rule: &Rule, window: &mut Window, cx: &mut Context<AgentReplay>) -> Self {
        Self {
            method: if rule.is_domain_boundary() { 2 } else { 0 },
            fields: FIELDS.map(|_| cx.new(|cx| InputState::new(window, cx))),
            error: None,
        }
    }

    fn add(view: &mut AgentReplay, cx: &mut Context<AgentReplay>) {
        let panel = &mut view.review;
        let (Some(book), Some(draft)) = (&mut panel.book, &mut panel.draft) else {
            return;
        };
        let [id, tool, criterion, example, violation] = draft
            .fields
            .each_ref()
            .map(|state| state.read(cx).value().trim().to_owned());
        let result = book.rules[panel.selected].propose(Proposal {
            id,
            tool,
            criterion,
            example,
            violation,
            method: METHODS[draft.method].0,
        });
        match result {
            Ok(()) => panel.draft = None,
            Err(error) => draft.error = Some(error),
        }
    }

    pub(super) fn render(&self, rule: &Rule, cx: &Context<AgentReplay>, p: Palette) -> Div {
        let hint = match METHODS[self.method].0 {
            Method::Test => "Précisez l’entrée et le résultat attendu.",
            Method::Lint => "Nommez la convention et le seuil que l’outil doit signaler.",
            Method::StaticAnalysis => "Précisez les modules concernés et la dépendance interdite.",
            Method::Ci => "Nommez l’étape du pipeline et sa condition de réussite.",
        };
        let methods = p.tabs(
            "verification-method",
            METHODS.iter().map(|(_, label)| *label),
            self.method,
            cx,
            |v, ix, _| {
                if let Some(draft) = &mut v.review.draft {
                    draft.method = ix;
                }
            },
        );
        let content = div()
            .px_6()
            .py_2()
            .flex()
            .flex_col()
            .gap_2()
            .child(heading(rule.text.clone()))
            .child(p.note("Proposition en mémoire · Aucun contrôle ne sera lancé."))
            .child(methods)
            .child(p.note(hint))
            .children(
                FIELDS
                    .into_iter()
                    .zip(&self.fields)
                    .map(|((id, label), state)| field(id, label, state, false, p)),
            )
            .when_some(self.error, |d, error| {
                d.child(p.status("proposal-error", error))
            })
            .child(
                row()
                    .gap_2()
                    .child(p.button("proposal-add", "Ajouter", cx, Self::add))
                    .child(p.button("proposal-cancel", "Annuler", cx, |v, _| {
                        v.review.draft = None
                    })),
            );
        div().flex_1().min_h_0().child(reader::document(
            "proposal-form",
            "Proposer un contrôle",
            content,
        ))
    }
}
