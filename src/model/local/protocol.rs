use std::path::Path;

use serde::Deserialize;

use super::{Harness, Session, read, source, valid_id};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
pub(crate) enum Variant {
    A,
    B,
    C,
    #[serde(other)]
    Unknown,
}

impl Variant {
    pub const ALL: [Self; 3] = [Self::A, Self::B, Self::C];

    pub fn label(self) -> &'static str {
        match self {
            Self::A => "A",
            Self::B => "B",
            Self::C => "C",
            Self::Unknown => "?",
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum SuppliedTest<'a> {
    None,
    Provided(&'a str),
    Unknown,
    Conflict,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Conditions {
    source: String,
    thread: String,
    parent: Option<String>,
    variant: Option<Variant>,
    pub task: Option<String>,
    pub model: Option<String>,
    pub revision: Option<String>,
    pub prompt: Option<String>,
    test: Option<String>,
    #[serde(default)]
    no_test: bool,
    pub edit: Option<String>,
    pub snapshot: Option<String>,
}

impl Conditions {
    pub fn supplied_test(&self) -> SuppliedTest<'_> {
        match (self.no_test, self.test.as_deref()) {
            (true, None) => SuppliedTest::None,
            (false, Some(id)) if valid_id(id) => SuppliedTest::Provided(id),
            (true, Some(_)) => SuppliedTest::Conflict,
            _ => SuppliedTest::Unknown,
        }
    }
}

#[derive(Default)]
pub(crate) struct Report {
    pub source: Option<String>,
    rows: Vec<Conditions>,
}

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
                &mut row.task,
                &mut row.model,
                &mut row.revision,
                &mut row.prompt,
                &mut row.edit,
                &mut row.snapshot,
            ] {
                if field.as_deref().is_some_and(|id| !valid_id(id)) {
                    *field = None;
                }
            }
            rows.push(row);
        }
        Ok(Self {
            source: Some(path.display().to_string()),
            rows,
        })
    }

    pub fn bind<'a>(
        &'a self,
        harness: Harness,
        session: &'a Session,
        issues: &mut Vec<String>,
    ) -> Assignment<'a> {
        let mut matches = self.rows.iter().filter(|row| {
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
        let variant = data.and_then(|d| d.variant).unwrap_or(Variant::Unknown);
        let role = variant.label();
        if variant == Variant::Unknown {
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
        Assignment {
            variant,
            data,
            model,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Assignment<'a> {
    pub variant: Variant,
    pub data: Option<&'a Conditions>,
    pub model: Option<&'a str>,
}

pub(crate) fn validate(runs: [Assignment<'_>; 3], issues: &mut Vec<String>) {
    for variant in Variant::ALL {
        let role = variant.label();
        match runs.iter().filter(|run| run.variant == variant).count() {
            0 => issues.push(format!("Variante {role} manquante")),
            1 => (),
            _ => issues.push(format!("Variante {role} en double")),
        }
    }
    if runs.map(|run| run.variant) != Variant::ALL {
        return;
    }
    let [Some(a), Some(b), Some(c)] = runs.map(|run| run.data) else {
        return;
    };
    for (run, data) in runs.into_iter().zip([a, b, c]) {
        let role = run.variant.label();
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
        match (run.variant, data.supplied_test()) {
            (_, SuppliedTest::Unknown) => issues.push(format!("{role} · Test fourni inconnu")),
            (_, SuppliedTest::Conflict) => {
                issues.push(format!("{role} · Déclarations de test contradictoires"))
            }
            (Variant::A, SuppliedTest::None)
            | (Variant::B | Variant::C, SuppliedTest::Provided(_)) => (),
            (Variant::A, _) => {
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
    if let (SuppliedTest::Provided(left), SuppliedTest::Provided(right)) =
        (b.supplied_test(), c.supplied_test())
        && left != right
    {
        issues.push("C · Test différent de B".into());
    }
}
