//! Indexer avant la fusion pour pouvoir retirer chaque ancienne contribution.
use super::{
    CacheStatus, Harness, Library, Systems, codex, profiles::Profiles, sources::Contribution,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    env, fs,
    io::{self, Write},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

// À changer dès que l’interprétation des journaux ou les calculs évoluent,
// même si les anciennes données restent désérialisables.
const FORMAT: u32 = 9;

#[derive(Serialize, Deserialize)]
struct Index<T> {
    format: u32,
    checksum: u64,
    contributions: T,
}

// FNV-1a sur les métadonnées sérialisées. Détecte aussi un JSON encore lisible
// auquel il manque par exemple une session ou une édition.
fn checksum(parts: &[impl Serialize]) -> serde_json::Result<u64> {
    Ok(serde_json::to_vec(parts)?
        .into_iter()
        .fold(0xcbf29ce484222325, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
        }))
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub(super) enum Kind {
    Copilot,
    Export,
    Codex,
    Claude,
    Antigravity,
}

#[derive(Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub(super) struct Source {
    pub path: PathBuf,
    pub kind: Kind,
    pub system: Systems,
    stamp: Option<Stamp>,
}

#[derive(Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
enum Stamp {
    Missing,
    File {
        device: u64,
        inode: u64,
        size: u64,
        modified: (i64, i64),
        changed: (i64, i64),
    },
}

impl Stamp {
    fn read(path: &Path) -> Option<Self> {
        match path.symlink_metadata() {
            Ok(metadata) => Self::from_metadata(&metadata),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Some(Self::Missing),
            Err(_) => None,
        }
    }

    fn from_metadata(m: &fs::Metadata) -> Option<Self> {
        m.is_file().then(|| Self::File {
            device: m.dev(),
            inode: m.ino(),
            size: m.len(),
            modified: (m.mtime(), m.mtime_nsec()),
            changed: (m.ctime(), m.ctime_nsec()),
        })
    }
}

impl Source {
    pub(super) fn new(path: PathBuf, kind: Kind, profiles: &Profiles) -> Self {
        let path = std::path::absolute(&path).unwrap_or(path);
        let system = profiles.system(&path);
        let stamp = Stamp::read(&path);
        Self {
            path,
            kind,
            system,
            stamp,
        }
    }

    pub(super) fn unchanged(&self) -> bool {
        self.stamp.is_some() && self.stamp == Stamp::read(&self.path)
    }

    // L'absence est vérifiable à chaque découverte, contrairement à un échec
    // de lecture passager sur un fichier dont les métadonnées n'ont pas changé.
    pub(super) fn confirmed_missing(&self, error: &io::Error) -> bool {
        self.stamp == Some(Stamp::Missing) && error.kind() == io::ErrorKind::NotFound
    }

    pub(super) fn open_unchanged(&self) -> Option<fs::File> {
        if !matches!(self.stamp, Some(Stamp::File { .. })) || !self.unchanged() {
            return None;
        }
        let file = fs::File::open(&self.path).ok()?;
        (self.stamp == Stamp::from_metadata(&file.metadata().ok()?)).then_some(file)
    }
}

pub(super) fn directory() -> Option<PathBuf> {
    env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .map(|p| p.join(".cache"))
        })
        .map(|p| p.join("agent-replay"))
}

fn name(harness: Harness) -> &'static str {
    match harness {
        Harness::Copilot => "copilot-v1.json",
        Harness::Codex => "codex-v1.json",
        Harness::Claude => "claude-v1.json",
        Harness::Antigravity => "antigravity-v1.json",
    }
}

fn is_artifact(file: &str) -> bool {
    Harness::ALL.into_iter().any(|harness| {
        let index = name(harness);
        file == index
            || file
                .strip_prefix(index.trim_end_matches("json"))
                .and_then(|s| s.strip_suffix(".tmp"))
                .is_some_and(|pid| {
                    pid.bytes().all(|b| b.is_ascii_digit()) && pid.parse::<u32>().is_ok()
                })
    })
}

fn safe_to_change<'a>(
    path: &Path,
    mut inputs: impl Iterator<Item = &'a PathBuf>,
) -> io::Result<()> {
    let reserved = match path.symlink_metadata() {
        Ok(meta) => {
            !meta.is_file()
                || inputs.any(|p| {
                    p.metadata()
                        .is_ok_and(|m| m.dev() == meta.dev() && m.ino() == meta.ino())
                })
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            // Une source manquante doit rester absente pour l’autre bibliothèque.
            let parent = path.parent().unwrap().canonicalize()?;
            inputs.any(|p| {
                p.file_name()
                    .is_some_and(|s| s.eq_ignore_ascii_case(path.file_name().unwrap()))
                    && std::path::absolute(p)
                        .ok()
                        .and_then(|input| input.parent()?.canonicalize().ok())
                        .is_some_and(|dir| dir == parent)
            })
        }
        Err(error) => return Err(error),
    };
    if reserved {
        return Err(io::Error::other("Emplacement réservé ou non ordinaire"));
    }
    Ok(())
}

fn open_directory(directory: &Path) -> io::Result<fs::File> {
    if !directory.symlink_metadata()?.is_dir() {
        return Err(io::Error::other("Dossier de cache inaccessible"));
    }
    fs::File::open(directory)
}

pub(super) struct Entry {
    path: PathBuf,
    temporary: PathBuf,
    lock: fs::File,
}

impl Drop for Entry {
    fn drop(&mut self) {
        // Un processus lancé en parallèle peut encore détenir une copie du descripteur.
        let _ = self.lock.unlock();
    }
}

pub(super) fn entry<'a>(
    directory: &Path,
    harness: Harness,
    inputs: impl Iterator<Item = &'a PathBuf> + Clone,
) -> io::Result<Entry> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(directory)?;
    // Garder le verrou jusqu’au renommage. Si un vidage a déjà commencé,
    // lire directement les journaux sans attendre ni publier ensuite.
    let lock = open_directory(directory)?;
    lock.try_lock_shared()?;
    let path = directory.join(name(harness));
    let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
    safe_to_change(&path, inputs.clone())?;
    safe_to_change(&temporary, inputs)?;
    Ok(Entry {
        path,
        temporary,
        lock,
    })
}

pub(super) fn clear<'a>(
    directory: &Path,
    inputs: impl Iterator<Item = &'a PathBuf> + Clone,
) -> io::Result<()> {
    let lock = match open_directory(directory) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        result => result?,
    };
    lock.try_lock()?;
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        if entry.file_name().to_str().is_some_and(is_artifact) {
            let path = entry.path();
            safe_to_change(&path, inputs.clone())?;
            fs::remove_file(path)?;
        }
    }
    lock.unlock()
}

pub(super) fn open(
    entry: Option<Entry>,
    harness: Harness,
    mut files: Vec<Source>,
    mut warnings: Vec<String>,
    title_roots: &[PathBuf],
) -> Library {
    // Deux chemins vers le même fichier ne prouvent pas l'existence de deux copies.
    let mut seen = HashSet::new();
    files.retain(|file| match file.stamp {
        Some(Stamp::File { device, inode, .. }) => seen.insert((file.kind, device, inode)),
        _ => true,
    });
    let (mut status, previous) = match &entry {
        Some(entry) if !files.is_empty() => match restore(&entry.path) {
            Ok(parts) if parts.iter().flat_map(|p| &p.files).eq(&files) => {
                (CacheStatus::Restored, parts)
            }
            Ok(parts) => (CacheStatus::Updated, parts),
            Err(status) => (status, Vec::new()),
        },
        Some(_) => (CacheStatus::Skipped, Vec::new()),
        None => (CacheStatus::Unavailable, Vec::new()),
    };
    let mut parts = if status == CacheStatus::Restored {
        previous
    } else {
        refresh(&files, previous)
    };
    if !warnings.is_empty() {
        status = CacheStatus::Skipped;
    } else if let Some(entry) = entry
        && !matches!(
            status,
            CacheStatus::Restored | CacheStatus::Skipped | CacheStatus::Unavailable
        )
    {
        // Réessayer les sources illisibles au prochain passage. Une erreur
        // d'ouverture ne décrit pas durablement le contenu du fichier.
        let valid: Vec<_> = parts.iter().filter(|p| !p.failed).collect();
        if valid.is_empty()
            || !valid
                .iter()
                .flat_map(|p| &p.files)
                .all(|f| f.path.is_absolute() && f.unchanged())
        {
            status = CacheStatus::Skipped;
        } else if save(&entry, &valid).is_err() {
            status = CacheStatus::Unavailable;
        }
    }

    // Un renommage peut laisser le journal intact. Appliquer les noms après
    // le cache des journaux, avant de réunir les copies Windows et WSL.
    if !title_roots.is_empty() && !parts.is_empty() {
        super::titles::apply(harness, title_roots, &mut parts);
    }
    let mut sessions = Vec::new();
    let journals = parts
        .iter()
        .filter_map(|part| part.readable)
        .reduce(Systems::union);
    for (index, mut part) in parts.into_iter().enumerate() {
        for session in &mut part.sessions {
            session.locate_in(index);
        }
        sessions.extend(part.sessions);
        warnings.extend(part.warnings);
    }
    if harness == Harness::Antigravity {
        super::antigravity::resolve_copies(&mut sessions);
    }
    let mut library = Library::collect(sessions, warnings);
    if harness != Harness::Copilot {
        codex::group_agents(&mut library);
    }
    library.files = files;
    library.journals = journals;
    library.cache = status;
    library
}

fn refresh(files: &[Source], previous: Vec<Contribution>) -> Vec<Contribution> {
    let mut known = HashMap::<_, Vec<_>>::new();
    for part in previous {
        known.entry(part.files.clone()).or_default().push(part);
    }
    // Une taille croissante ne prouve pas la continuité du préfixe. Relire le
    // journal changé en entier, y compris une éventuelle dernière ligne coupée.
    let (journals, exports) = files.split_at(files.partition_point(|f| f.kind != Kind::Export));
    journals
        .chunks(1)
        .chain((!exports.is_empty()).then_some(exports))
        .map(|group| {
            known
                .get_mut(group)
                .and_then(Vec::pop)
                .unwrap_or_else(|| Contribution::read(group))
        })
        .collect()
}

fn restore(path: &Path) -> Result<Vec<Contribution>, CacheStatus> {
    let data = fs::read(path).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => CacheStatus::Created,
        _ => CacheStatus::Unavailable,
    })?;
    let index = serde_json::from_slice::<Index<Vec<Contribution>>>(&data).map_err(|_| {
        // Les anciens formats contenaient la bibliothèque déjà fusionnée.
        if serde_json::from_slice::<serde_json::Value>(&data).is_ok_and(|value| {
            value["format"]
                .as_u64()
                .is_some_and(|v| v != u64::from(FORMAT))
                || (value["files"].is_array() && value["sessions"].is_array())
        }) {
            CacheStatus::RebuiltIncompatible
        } else {
            CacheStatus::RebuiltDamaged
        }
    })?;
    if index.format != FORMAT {
        return Err(CacheStatus::RebuiltIncompatible);
    }
    if checksum(&index.contributions).ok() != Some(index.checksum) {
        return Err(CacheStatus::RebuiltDamaged);
    }
    Ok(index.contributions)
}

fn save(entry: &Entry, contributions: &[&Contribution]) -> io::Result<()> {
    let metadata = serde_json::to_vec(&Index {
        format: FORMAT,
        checksum: checksum(contributions)?,
        contributions,
    })?;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&entry.temporary)?;
    let result = file
        .write_all(&metadata)
        .and_then(|_| file.sync_all())
        .and_then(|_| fs::rename(&entry.temporary, &entry.path));
    if result.is_err() {
        let _ = fs::remove_file(&entry.temporary);
    }
    result
}
