//! Une bibliothèque est réutilisable uniquement pour les mêmes sources, dans le
//! même ordre. La fusion des copies et le rapprochement OTel en dépendent.
use super::{CacheStatus, Harness, Library};
use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    io::{self, Write},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

// À changer dès que l’interprétation des journaux ou les calculs évoluent,
// même si les anciennes données restent désérialisables.
const FORMAT: u32 = 1;

#[derive(Serialize, Deserialize)]
struct Index<T> {
    format: u32,
    checksum: u64,
    library: T,
}

// FNV-1a sur les métadonnées sérialisées. Détecte aussi un JSON encore lisible
// auquel il manque par exemple une session ou une édition.
fn checksum(library: &Library) -> serde_json::Result<u64> {
    Ok(serde_json::to_vec(library)?
        .into_iter()
        .fold(0xcbf29ce484222325, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
        }))
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Kind {
    Copilot,
    Export,
    Codex,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Source {
    pub path: PathBuf,
    pub kind: Kind,
    stamp: Option<Stamp>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Stamp {
    device: u64,
    inode: u64,
    size: u64,
    modified: (i64, i64),
    changed: (i64, i64),
}

impl Stamp {
    fn read(path: &Path) -> Option<Self> {
        Self::from_metadata(&path.symlink_metadata().ok()?)
    }

    fn from_metadata(m: &fs::Metadata) -> Option<Self> {
        m.is_file().then(|| Self {
            device: m.dev(),
            inode: m.ino(),
            size: m.len(),
            modified: (m.mtime(), m.mtime_nsec()),
            changed: (m.ctime(), m.ctime_nsec()),
        })
    }
}

impl Source {
    pub(super) fn new(path: PathBuf, kind: Kind) -> Self {
        let path = std::path::absolute(&path).unwrap_or(path);
        let stamp = Stamp::read(&path);
        Self { path, kind, stamp }
    }

    pub(super) fn unchanged(&self) -> bool {
        self.stamp.is_some() && self.stamp == Stamp::read(&self.path)
    }

    pub(super) fn open_unchanged(&self) -> Option<fs::File> {
        if !self.unchanged() {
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
    files: Vec<Source>,
    warnings: Vec<String>,
    import: impl FnOnce(&[Source], Vec<String>) -> Library,
) -> Library {
    let status = if !warnings.is_empty()
        || files.is_empty()
        || files
            .iter()
            .any(|f| f.stamp.is_none() || !f.path.is_absolute())
    {
        CacheStatus::Skipped
    } else if let Some(entry) = &entry {
        match restore(&entry.path, &files) {
            Ok(library) => return library,
            Err(reason) => reason,
        }
    } else {
        CacheStatus::Unavailable
    };
    let mut library = import(&files, warnings);
    library.files = files;
    library.cache = status;
    if let Some(entry) = entry
        && !matches!(status, CacheStatus::Skipped | CacheStatus::Unavailable)
    {
        if !library.files.iter().all(Source::unchanged) {
            library.cache = CacheStatus::Skipped;
        } else if save(&entry, &library).is_err() {
            library.cache = CacheStatus::Unavailable;
        }
    }
    library
}

fn restore(path: &Path, files: &[Source]) -> Result<Library, CacheStatus> {
    let data = fs::read(path).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => CacheStatus::Created,
        _ => CacheStatus::Unavailable,
    })?;
    let index = serde_json::from_slice::<Index<Library>>(&data).map_err(|_| {
        // L’ancien index était une bibliothèque sans numéro de format.
        if serde_json::from_slice::<Library>(&data).is_ok() {
            CacheStatus::RebuiltIncompatible
        } else {
            CacheStatus::RebuiltDamaged
        }
    })?;
    if index.format != FORMAT {
        return Err(CacheStatus::RebuiltIncompatible);
    }
    let mut library = index.library;
    if library.files != files {
        return Err(CacheStatus::Updated);
    }
    if checksum(&library).ok() != Some(index.checksum) {
        return Err(CacheStatus::RebuiltDamaged);
    }
    library.cache = CacheStatus::Restored;
    Ok(library)
}

fn save(entry: &Entry, library: &Library) -> io::Result<()> {
    let metadata = serde_json::to_vec(&Index {
        format: FORMAT,
        checksum: checksum(library)?,
        library,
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
