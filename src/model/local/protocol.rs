use std::path::Path;

use serde::Deserialize;

use super::{Harness, Session, read, source, valid_id};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Conditions {
    source: String,
    thread: String,
    parent: Option<String>,
    variant: Option<String>,
    pub task: Option<String>,
    pub model: Option<String>,
    pub revision: Option<String>,
    pub prompt: Option<String>,
    pub test: Option<String>,
    #[serde(default)]
    pub no_test: bool,
    pub edit: Option<String>,
    pub snapshot: Option<String>,
}

#[derive(Default)]
pub(crate) struct Report(Vec<Conditions>);

impl Report {
    pub fn open(path: &Path) -> Result<Self, String> {
        let data =
            read(path).ok_or("Rapport illisible. Vérifiez le chemin et la limite de 1 Mio.")?;
        let data = data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&data);
        let mut rows = Vec::new();
        for (ix, line) in data.split(|b| *b == b'\n').enumerate() {
            if line.trim_ascii().is_empty() {
                continue;
            }
            let mut row: Conditions = serde_json::from_slice(line)
                .map_err(|_| format!("Rapport JSONL invalide à la ligne {}.", ix + 1))?;
            for field in [
                &mut row.variant,
                &mut row.task,
                &mut row.model,
                &mut row.revision,
                &mut row.prompt,
                &mut row.test,
                &mut row.edit,
                &mut row.snapshot,
            ] {
                if field.as_deref().is_some_and(|id| !valid_id(id)) {
                    *field = None;
                }
            }
            rows.push(row);
        }
        Ok(Self(rows))
    }

    pub fn bind<'a>(
        &'a self,
        harness: Harness,
        session: &'a Session,
        issues: &mut Vec<String>,
    ) -> Assignment<'a> {
        let mut matches = self.0.iter().filter(|row| {
            row.source == source(harness, session)
                && row.thread == session.id
                && row.parent == session.parent_id
        });
        let data = match (matches.next(), matches.next()) {
            (_, Some(_)) => {
                issues.push(format!("{} · Déclarations multiples", session.id));
                None
            }
            (row, None) => row,
        };
        let role = data.and_then(|d| d.variant.as_deref()).unwrap_or("?");
        if !matches!(role, "A" | "B" | "C") {
            issues.push(format!("{} · Variante inconnue", session.id));
        }
        let declared = data.and_then(|d| d.model.as_deref());
        let model = match session.models.len() {
            0 => declared,
            1 => {
                let observed = session.models.first().map(String::as_str);
                if declared.is_some() && declared != observed {
                    issues.push(format!("{role} · Modèle incompatible avec le journal"));
                }
                observed
            }
            _ => {
                issues.push(format!("{role} · Plusieurs modèles sur le fil entier"));
                None
            }
        };
        Assignment { role, data, model }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Assignment<'a> {
    pub role: &'a str,
    pub data: Option<&'a Conditions>,
    pub model: Option<&'a str>,
}

pub(crate) fn validate(runs: [Assignment<'_>; 3], issues: &mut Vec<String>) {
    for role in ["A", "B", "C"] {
        match runs.iter().filter(|run| run.role == role).count() {
            0 => issues.push(format!("Variante {role} manquante")),
            1 => (),
            _ => issues.push(format!("Variante {role} en double")),
        }
    }
    if runs.map(|run| run.role) != ["A", "B", "C"] {
        return;
    }
    let [a, b, c] = runs.map(|run| run.data.expect("une variante identifiée a une déclaration"));
    for run in runs {
        let role = run.role;
        let data = run.data.unwrap();
        for (name, value, reference) in [
            ("Tâche", data.task.as_deref(), a.task.as_deref()),
            (
                "Révision initiale",
                data.revision.as_deref(),
                a.revision.as_deref(),
            ),
            ("Modèle", run.model, runs[0].model),
        ] {
            let suffix = if name == "Modèle" { "" } else { "e" };
            if value.is_none() {
                issues.push(format!("{role} · {name} inconnu{suffix}"));
            } else if reference.is_some() && value != reference {
                issues.push(format!("{role} · {name} différent{suffix} de A"));
            }
        }
        if data.prompt.is_none() {
            issues.push(format!("{role} · Consigne inconnue"));
        }
        if data.snapshot.is_none() {
            issues.push(format!("{role} · Snapshot inconnu"));
        }
        match (role, data.no_test, data.test.is_some()) {
            (_, false, false) => issues.push(format!("{role} · Test fourni inconnu")),
            ("A", true, false) | ("B" | "C", false, true) => (),
            ("A", _, _) => {
                issues.push("A · Un test est déclaré pour la référence sans test".into())
            }
            _ => issues.push(format!("{role} · Test requis par le protocole")),
        }
    }
    if a.prompt.is_some() && b.prompt.is_some() && b.prompt != a.prompt {
        issues.push("B · Consigne différente de A".into());
    }
    if a.prompt.is_some() && c.prompt == a.prompt {
        issues.push("C · Consigne identique à A".into());
    }
    if b.test.is_some() && c.test.is_some() && c.test != b.test {
        issues.push("C · Test différent de B".into());
    }
}
