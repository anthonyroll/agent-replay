//! Une bibliothèque est réutilisable uniquement pour les mêmes sources, dans le
//! même ordre. La fusion des copies et le rapprochement OTel en dépendent.
use super::{Harness, Library};
use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    io::{self, Write},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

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
        .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".cache")))
        .map(|p| p.join("agent-replay"))
}

pub(super) fn path<'a>(
    directory: &Path,
    harness: Harness,
    mut inputs: impl Iterator<Item = &'a PathBuf>,
) -> Option<PathBuf> {
    let name = match harness {
        Harness::Copilot => "copilot-v1.json",
        Harness::Codex => "codex-v1.json",
    };
    let path = directory.join(name);
    match path.symlink_metadata() {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Some(path),
        Ok(meta) if meta.is_file() => {
            // Un fichier explicitement choisi pour l'une ou l'autre bibliothèque
            // reste en lecture seule, même s'il occupe le chemin de l'index.
            let collision = inputs.any(|p| {
                p.file_name().is_some_and(|s| s.eq_ignore_ascii_case(name))
                    && p.metadata()
                        .is_ok_and(|m| m.dev() == meta.dev() && m.ino() == meta.ino())
            });
            (!collision).then_some(path)
        }
        _ => None,
    }
}

pub(super) fn open(
    path: Option<PathBuf>,
    files: Vec<Source>,
    warnings: Vec<String>,
    import: impl FnOnce(&[Source], Vec<String>) -> Library,
) -> Library {
    let path = path.filter(|_| {
        warnings.is_empty()
            && !files.is_empty()
            && files
                .iter()
                .all(|f| f.stamp.is_some() && f.path.is_absolute())
    });
    if let Some(path) = &path
        && let Ok(data) = fs::read(path)
        && let Ok(library) = serde_json::from_slice::<Library>(&data)
        && library.files == files
    {
        return library;
    }
    let mut library = import(&files, warnings);
    library.files = files;
    if let Some(path) = path
        && library.files.iter().all(Source::unchanged)
    {
        // L’index est facultatif. Un échec d’écriture ne doit pas masquer l’import.
        let _ = save(&path, &library);
    }
    library
}

fn save(path: &Path, library: &Library) -> io::Result<()> {
    let metadata = serde_json::to_vec(library)?;
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path.parent().unwrap())?;
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)?;
    let result = file
        .write_all(&metadata)
        .and_then(|_| fs::rename(&tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}
