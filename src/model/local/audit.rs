//! Indices tirés du diff déjà ouvert. Ils ne constituent jamais une annotation.

use super::{Rule, rules::directive};
use std::collections::BTreeSet;

#[derive(Default)]
pub(crate) struct Evidence {
    files: Vec<File>,
}

#[derive(Default)]
struct File {
    path: String,
    deleted: bool,
    changed: bool,
    section: Option<String>,
    removed: BTreeSet<String>,
    added: Vec<(String, String, Option<usize>)>,
}

impl Evidence {
    pub fn file(&mut self, old: &str, new: &str) {
        let deleted = new == "/dev/null";
        self.files.push(File {
            path: if deleted { old } else { new }.to_owned(),
            deleted,
            ..File::default()
        });
    }

    pub fn hunk(&mut self) {
        if let Some(file) = self.files.last_mut() {
            file.section = None;
        }
    }

    pub fn line(&mut self, sign: u8, text: &str, number: Option<usize>) {
        let Some(file) = self.files.last_mut() else {
            return;
        };
        file.changed |= sign != b' ';
        let text = text.trim();
        let name = file.path.rsplit(['/', '\\']).next();
        let key = match name {
            Some("Cargo.toml") => {
                if text.starts_with('[') {
                    if sign != b'-' {
                        file.section = matches!(
                            text,
                            "[dependencies]"
                                | "[dev-dependencies]"
                                | "[build-dependencies]"
                                | "[workspace.dependencies]"
                        )
                        .then(|| text.to_owned());
                    }
                    return;
                }
                let Some((key, value)) = text.split_once('=') else {
                    return;
                };
                let key = key.trim();
                if !key
                    .chars()
                    .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-'))
                    || !value.trim_start().starts_with(['"', '\'', '{'])
                {
                    return;
                }
                key
            }
            Some("package.json") => {
                if text.starts_with('}') && sign != b'-' {
                    file.section = None;
                }
                let Some((key, value)) = text.split_once(':') else {
                    return;
                };
                let Some(key) = key
                    .trim()
                    .strip_prefix('"')
                    .and_then(|k| k.strip_suffix('"'))
                else {
                    return;
                };
                if value.trim() == "{" && sign != b'-' {
                    file.section = matches!(
                        key,
                        "dependencies"
                            | "devDependencies"
                            | "peerDependencies"
                            | "optionalDependencies"
                    )
                    .then(|| key.to_owned());
                    return;
                }
                if !value.trim_start().starts_with('"') {
                    return;
                }
                key
            }
            _ => return,
        };
        if let Some(section) = &file.section
            && !key.is_empty()
        {
            match sign {
                b'-' => {
                    file.removed.insert(key.to_owned());
                }
                b'+' => file.added.push((section.clone(), key.to_owned(), number)),
                _ => {}
            }
        }
    }

    fn additions(&self) -> Vec<String> {
        let mut additions = Vec::new();
        for file in &self.files {
            for (section, key, number) in &file.added {
                if !file.deleted && !file.removed.contains(key) {
                    let line = number.map(|n| format!(":{n}")).unwrap_or_default();
                    additions.push(format!("{}{line} · {section} · +{key}", file.path));
                }
            }
        }
        additions
    }
}

pub(crate) struct Assessment {
    pub label: &'static str,
    pub reasons: Vec<String>,
}

impl Rule {
    pub fn assess(&self, evidence: Option<&Evidence>, annotated: bool) -> Assessment {
        let text = self.text.trim_end_matches('.').replace('’', "'");
        let lower = text.to_lowercase();
        let mut assessment = Assessment {
            label: "À apprécier",
            reasons: Vec::new(),
        };
        let dependency = [
            "demander un accord avant d'ajouter une dépendance",
            "demander un accord préalable avant d'ajouter une dépendance",
            "demander l'accord avant d'ajouter une dépendance",
            "demander une autorisation avant d'ajouter une dépendance",
            "demander l'autorisation avant d'ajouter une dépendance",
            "demander un accord avant tout ajout de dépendance",
            "ne pas ajouter de dépendance sans accord",
            "ne jamais ajouter de dépendance sans accord",
            "tout ajout de dépendance nécessite un accord préalable",
            "ask before adding dependencies",
            "ask before adding a dependency",
            "never add dependencies without approval",
        ]
        .iter()
        .find_map(|prefix| lower.strip_prefix(prefix));
        if let Some(suffix) = dependency {
            assessment.label = "Applicabilité indéterminée";
            if let Some(diff) = evidence {
                let additions = diff.additions();
                if !additions.is_empty() {
                    assessment.reasons.extend(additions);
                    if !annotated {
                        assessment.reasons.push(
                            "Accord non documenté par le diff. Vérifier l’autorisation préalable."
                                .into(),
                        );
                    }
                    if suffix.is_empty() {
                        assessment.label = if annotated {
                            "Applicable · Ajout de dépendance"
                        } else {
                            "Applicable · Violation potentielle à vérifier"
                        };
                    } else {
                        assessment
                            .reasons
                            .push("Condition ou exception à vérifier.".into());
                    }
                } else {
                    assessment.reasons.push(
                        "Aucun ajout identifiable dans les sections de dépendances visibles."
                            .into(),
                    );
                }
            }
        } else if let Some((required, action)) = directive(&text)
            && let Some(target) = action
                .strip_prefix("modifier ")
                .or_else(|| action.strip_prefix("edit "))
        {
            let target = target.trim_matches('`');
            assessment.label = "Applicabilité indéterminée";
            if evidence.is_some_and(|diff| diff.files.iter().any(|f| f.changed && f.path == target))
            {
                assessment.label = if required || annotated {
                    "Applicable · Fichier modifié"
                } else {
                    "Applicable · Violation potentielle à vérifier"
                };
                assessment
                    .reasons
                    .push(format!("Le diff modifie la cible explicite {target}."));
            } else {
                assessment
                    .reasons
                    .push("Cible exacte non établie dans le diff visible.".into());
            }
        }
        if let Some(diff) = evidence {
            for file in &diff.files {
                if file.changed
                    && file.deleted
                    && (text == format!("@{}", file.path)
                        || text.contains(&format!("]({})", file.path)))
                {
                    assessment.reasons.push(format!(
                        "Référence à vérifier · {} supprimé dans ce diff. Cible non consultée.",
                        file.path
                    ));
                }
            }
        } else {
            assessment
                .reasons
                .push("Diff indisponible ou en cours de chargement.".into());
        }
        assessment
    }
}
