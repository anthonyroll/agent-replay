//! Comparer les lignes des seuls documents ouverts dans le fil courant.

use super::{Rule, RuleBook};
use std::{collections::BTreeMap, path::PathBuf};

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Scope {
    Global,
    Project,
    Manual,
}

impl Scope {
    pub fn label(self) -> &'static str {
        match self {
            Self::Global => "Globale",
            Self::Project => "Projet",
            Self::Manual => "Portée inconnue",
        }
    }
}

struct Document {
    scope: Scope,
    lines: Vec<(usize, String)>,
}

#[derive(Default)]
pub(crate) struct RuleSet(BTreeMap<PathBuf, Document>);

impl RuleSet {
    // Garder uniquement le texte et sa provenance. Un remplacement au même
    // chemin retire l'ancienne version, même si certaines lignes sont identiques.
    pub fn replace(&mut self, previous: Option<RuleBook>, current: &RuleBook) {
        if let Some(book) = previous {
            self.0.insert(
                book.path,
                Document {
                    scope: book.scope,
                    lines: book.rules.into_iter().map(|r| (r.line, r.text)).collect(),
                },
            );
        }
        self.0.remove(&current.path);
    }

    pub fn compare(&self, book: &RuleBook, rule: &Rule) -> String {
        let current = format!(
            "{} · {}:{}",
            book.scope.label(),
            book.path.display(),
            rule.line
        );
        let target = directive(&rule.text);
        let mut findings = Vec::new();
        let mut omitted = 0;
        let mut compare = |path: &std::path::Path, scope: Scope, line: usize, text: &str| {
            let same_scope = book.path == path
                || (book.scope == scope
                    && scope == Scope::Project
                    && book.path.parent() == path.parent());
            let relation = if text == rule.text {
                "Répétition"
            } else if let (Some((a, left)), Some((b, right))) = (target, directive(text))
                && a != b
                && left == right
            {
                if same_scope {
                    "Contradiction"
                } else {
                    "Consignes opposées"
                }
            } else {
                return;
            };
            if findings.len() >= 20 {
                omitted += 1;
                return;
            }
            let scope_note = if same_scope {
                ""
            } else {
                " · Portées à vérifier"
            };
            let suggestion = if text == rule.text {
                suggestion(text)
            } else {
                ""
            };
            findings.push(format!(
                "{relation}{scope_note}{suggestion}\n{} · {}:{line} · {text}",
                scope.label(),
                path.display()
            ));
        };
        for other in &book.rules {
            if other.line != rule.line {
                compare(&book.path, book.scope, other.line, &other.text);
            }
        }
        for (path, document) in &self.0 {
            for (line, text) in &document.lines {
                compare(path, document.scope, *line, text);
            }
        }
        if omitted != 0 {
            findings.push(format!("{omitted} autres correspondances non affichées."));
        }
        if findings.is_empty() {
            format!("{current} · Aucune répétition ou opposition explicite relevée.")
        } else {
            format!("{current}\n{}", findings.join("\n\n"))
        }
    }
}

// Conserver la casse de la cible, notamment pour les noms de fichiers.
pub(super) fn directive(text: &str) -> Option<(bool, &str)> {
    for (prefix, required) in [
        ("Toujours ", true),
        ("Ne jamais ", false),
        ("Always ", true),
        ("Never ", false),
    ] {
        if let Some(target) = text.trim_end_matches('.').strip_prefix(prefix)
            && !target.is_empty()
        {
            return Some((required, target));
        }
    }
    None
}

fn suggestion(text: &str) -> &'static str {
    let (trigger, action) = text.split_once(", ").unwrap_or(("", text));
    if matches!(
        trigger,
        "Avant chaque commit" | "Avant chaque push" | "Before each commit" | "Before each push"
    ) && matches!(
        action.trim_end_matches('.').trim_matches('`'),
        "cargo fmt --check"
            | "cargo check"
            | "cargo test"
            | "cargo clippy"
            | "npm run lint"
            | "pnpm lint"
            | "npm test"
            | "pnpm test"
            | "pytest"
            | "git diff --check"
    ) {
        " · Vérification au même événement, examiner un hook"
    } else if text.contains(" puis ") || text.contains(" then ") {
        " · Procédure répétée, examiner un skill"
    } else {
        ""
    }
}
