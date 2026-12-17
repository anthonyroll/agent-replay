//! État de travail local. Seul un choix explicite fournit un chemin à observer.
use super::{InstructionFile, read_file, save_state};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    hash::{DefaultHasher, Hasher},
    io,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Serialize, Deserialize)]
struct Reading {
    at: i128,
    fingerprint: u64,
}

impl Reading {
    fn observe(path: &Path) -> Option<Self> {
        let config = InstructionFile {
            path: path.to_owned(),
            global: false,
        };
        let file = config.open()?;
        let start = file.metadata().ok()?;
        let mut hash = DefaultHasher::new();
        hash.write(&read_file(file)?);
        let end = config.open()?.metadata().ok()?;
        if (
            start.dev(),
            start.ino(),
            start.len(),
            start.modified().ok()?,
        ) != (end.dev(), end.ino(), end.len(), end.modified().ok()?)
        {
            return None;
        }
        Some(Self {
            at: Timestamp::now().as_nanosecond(),
            fingerprint: hash.finish(),
        })
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct Detection {
    path: PathBuf,
    previous: Reading,
    current: Reading,
}

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Marker {
    pub label: String,
    pub date: Option<i128>,
    detection: Option<Detection>,
}

impl Marker {
    pub fn bounds(&self) -> Option<(i128, i128)> {
        if let Some(at) = self.date {
            return Some((at, at));
        }
        let d = self.detection.as_ref()?;
        Some((d.previous.at, d.current.at))
    }

    pub fn detected(&self) -> Option<(&Path, i128, i128)> {
        let d = self.detection.as_ref()?;
        Some((&d.path, d.previous.at, d.current.at))
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub(crate) struct History {
    pub markers: Vec<Marker>,
    watches: BTreeMap<PathBuf, Reading>,
    #[serde(skip)]
    pub unavailable: usize,
}

pub(crate) enum Action {
    Refresh,
    Watch(PathBuf),
    Stop(PathBuf),
    Annotate {
        index: Option<usize>,
        label: String,
        date: Option<i128>,
    },
}

impl History {
    pub fn paths(&self) -> impl Iterator<Item = &PathBuf> {
        self.watches.keys()
    }

    pub fn update(mut self, state: Option<&Path>, action: Action) -> Result<Self, &'static str> {
        match action {
            Action::Refresh => {
                if let Some(path) = state {
                    self = match fs::read(path) {
                        Ok(data) => serde_json::from_slice(&data)
                            .map_err(|_| "Historique illisible. Aucun changement enregistré.")?,
                        Err(e) if e.kind() == io::ErrorKind::NotFound => Self::default(),
                        Err(_) => return Err("Historique local inaccessible."),
                    };
                }
                if self.watches.is_empty() {
                    return Ok(self);
                }
                self.unavailable = 0;
                for (path, previous) in &mut self.watches {
                    let Some(current) = Reading::observe(path).filter(|r| r.at > previous.at)
                    else {
                        self.unavailable += 1;
                        continue;
                    };
                    if current.fingerprint != previous.fingerprint {
                        self.markers.push(Marker {
                            label: path
                                .file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .into(),
                            date: None,
                            detection: Some(Detection {
                                path: path.clone(),
                                previous: *previous,
                                current,
                            }),
                        });
                    }
                    // Même sans changement, le dernier relevé resserre le prochain intervalle.
                    *previous = current;
                }
            }
            Action::Watch(path) => {
                if self.watches.contains_key(&path) {
                    return Err("Cette configuration est déjà suivie.");
                }
                let reading = Reading::observe(&path)
                    .ok_or("Choisissez un fichier local absolu, sans lien, de 1 Mio au plus.")?;
                self.watches.insert(path, reading);
            }
            Action::Stop(path) => {
                self.watches.remove(&path);
                self.unavailable = self.unavailable.min(self.watches.len());
            }
            Action::Annotate { index, label, date } => {
                let label = label.trim();
                if label.is_empty() || label.len() > 256 || label.contains(char::is_control) {
                    return Err("Saisissez un libellé court sur une seule ligne.");
                }
                let detection = index
                    .map(|i| self.markers.get(i).ok_or("Repère introuvable."))
                    .transpose()?
                    .and_then(|m| m.detection.clone());
                match (&detection, date) {
                    (None, None) => return Err("Indiquez la date du changement."),
                    (Some(d), Some(at)) if at < d.previous.at || at > d.current.at => {
                        return Err("La date doit se situer entre les deux relevés.");
                    }
                    _ => {}
                }
                let marker = Marker {
                    label: label.to_owned(),
                    date,
                    detection,
                };
                if let Some(i) = index {
                    self.markers[i] = marker;
                } else {
                    self.markers.push(marker);
                }
            }
        }
        if let Some(path) = state {
            save_state(path, &self).map_err(|_| "Enregistrement de l’historique impossible.")?;
        }
        Ok(self)
    }
}
