//! Indices tirés du diff déjà ouvert. Ils ne constituent jamais une annotation.

use super::{Rule, rules::directive};
use std::collections::{BTreeMap, BTreeSet};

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
    previous_section: Option<String>,
    removed: BTreeMap<String, BTreeSet<String>>,
    added: Vec<(String, String, Option<usize>)>,
}

impl File {
    fn set_section(&mut self, sign: u8, name: Option<&str>) {
        if sign != b'-' {
            self.section = name.map(str::to_owned);
        }
        if sign != b'+' {
            self.previous_section = name.map(str::to_owned);
        }
    }
}

impl Evidence {
    pub fn file(&mut self, old: &str, new: &str) {
        let deleted = new == "/dev/null";
        let path = if deleted { old } else { new };
        self.files.push(File {
            path: if path.len() <= 4096 {
                path.to_owned()
            } else {
                String::new()
            },
            deleted,
            ..File::default()
        });
    }

    pub fn hunk(&mut self) {
        if let Some(file) = self.files.last_mut() {
            file.set_section(b' ', None);
        }
    }

    pub fn line(&mut self, sign: u8, text: &str, number: Option<usize>) {
        let Some(file) = self.files.last_mut() else {
            return;
        };
        if file.path.is_empty() {
            return;
        }
        file.changed |= sign != b' ';
        if text.len() > 4096 {
            file.set_section(sign, None);
            return;
        }
        let text = text.trim();
        let name = file.path.rsplit(['/', '\\']).next();
        let key = match name {
            Some("Cargo.toml") => {
                if text.starts_with('[') {
                    let recognized = matches!(
                        text,
                        "[dependencies]"
                            | "[dev-dependencies]"
                            | "[build-dependencies]"
                            | "[workspace.dependencies]"
                    );
                    file.set_section(sign, recognized.then_some(text));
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
                if text.starts_with('}') {
                    file.set_section(sign, None);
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
                if value.trim() == "{" {
                    let recognized = matches!(
                        key,
                        "dependencies"
                            | "devDependencies"
                            | "peerDependencies"
                            | "optionalDependencies"
                    );
                    file.set_section(sign, recognized.then_some(key));
                    return;
                }
                if !value.trim_start().starts_with('"') {
                    return;
                }
                key
            }
            _ => return,
        };
        if key.is_empty() {
            return;
        }
        if sign == b'-'
            && let Some(section) = &file.previous_section
        {
            file.removed
                .entry(section.clone())
                .or_default()
                .insert(key.to_owned());
        } else if sign == b'+'
            && let Some(section) = &file.section
        {
            file.added.push((section.clone(), key.to_owned(), number));
        }
    }

    fn additions(&self) -> Vec<String> {
        let mut additions = Vec::new();
        for file in &self.files {
            for (section, key, number) in &file.added {
                if !file.deleted
                    && file
                        .removed
                        .get(section)
                        .is_none_or(|keys| !keys.contains(key))
                {
                    if additions.len() == 20 {
                        additions.push("Autres ajouts visibles dans le diff.".into());
                        return additions;
                    }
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
            "demander un accord avant d'ajouter des dépendances",
            "demander un accord préalable avant d'ajouter une dépendance",
            "demander l'accord avant d'ajouter une dépendance",
            "demander une autorisation avant d'ajouter une dépendance",
            "demander l'autorisation avant d'ajouter une dépendance",
            "demander un accord avant tout ajout de dépendance",
            "ne pas ajouter de dépendance sans accord préalable",
            "ne pas ajouter de dépendance sans accord",
            "ne jamais ajouter de dépendance sans accord préalable",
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
