//! Détection à la demande. Le dossier de lancement reste hors de l’index.

use super::{
    Library, Origin, Session, Sources,
    index::{Kind, Source},
    sources::{LIMIT, local_path, read_lines},
};
use std::{
    fs::{self, File},
    io::{BufReader, Read},
    os::unix::fs::MetadataExt,
    path::{Component, Path, PathBuf},
};

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct InstructionRequest {
    journal: Source,
    thread: String,
    parent: Option<String>,
    origin: Origin,
}

impl Library {
    pub(crate) fn instruction_request(&self, session: &Session) -> Option<InstructionRequest> {
        let journal = self.files.get(session.journal?)?.clone();
        Some(InstructionRequest {
            journal,
            thread: session.id.clone(),
            parent: session.parent_id.clone(),
            origin: session.origin,
        })
    }
}

#[derive(Clone)]
pub(crate) struct InstructionFile {
    pub path: PathBuf,
    pub global: bool,
}

// Refuser aussi les liens intermédiaires et les chemins avec remontée.
fn directory(dir: &Path) -> bool {
    dir.is_absolute()
        && dir.as_os_str().len() < 4096
        && !dir.components().any(|c| matches!(c, Component::ParentDir))
        && dir
            .ancestors()
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .all(|p| p.symlink_metadata().is_ok_and(|m| m.is_dir()))
}

impl InstructionFile {
    fn candidate(path: PathBuf, global: bool) -> Option<Self> {
        let file = Self { path, global };
        file.metadata()?;
        Some(file)
    }

    fn metadata(&self) -> Option<fs::Metadata> {
        if !directory(self.path.parent()?) {
            return None;
        }
        let meta = self.path.symlink_metadata().ok()?;
        (meta.is_file() && meta.nlink() == 1).then_some(meta)
    }

    pub(crate) fn open(&self) -> Option<File> {
        // Une source proposée peut avoir été remplacée avant le choix.
        let expected = self.metadata()?;
        let file = File::open(&self.path).ok()?;
        let actual = file.metadata().ok()?;
        (expected.dev() == actual.dev() && expected.ino() == actual.ino()).then_some(file)
    }
}

impl InstructionRequest {
    fn launch_directory(&self) -> Option<PathBuf> {
        let file = self.journal.open_unchanged()?;
        let mut cwd = None;
        // Seul l’en-tête du journal natif peut situer le lancement.
        read_lines(BufReader::new(file.take(LIMIT + 1)), 0, |record, _| {
            let value = match (self.journal.kind, record["type"].as_str()) {
                (Kind::Codex, Some("session_meta")) if record["payload"]["id"] == self.thread => {
                    &record["payload"]["cwd"]
                }
                (Kind::Copilot, Some("session.start"))
                    if record["data"]["sessionId"] == self.thread =>
                {
                    let data = &record["data"];
                    data["context"].get("cwd").unwrap_or(&data["cwd"])
                }
                _ => return false,
            };
            cwd = value
                .as_str()
                .map(|path| local_path(path.strip_prefix(r"\\?\").unwrap_or(path)));
            false
        })
        .ok()?;
        cwd
    }

    pub(crate) fn discover(&self, sources: &Sources) -> (Vec<InstructionFile>, Option<usize>) {
        let mut files = Vec::new();
        let Some((root, profile)) = sources.instruction_roots(&self.journal) else {
            return (files, None);
        };
        let mut preferred = None;
        let codex = self.journal.kind == Kind::Codex;
        if let Some(cwd) = self.launch_directory()
            && root.parent().is_some()
            && cwd.starts_with(&root)
            && directory(&cwd)
        {
            files.extend(InstructionFile::candidate(cwd.join("AGENTS.md"), false));
            if !codex {
                files.extend(InstructionFile::candidate(cwd.join("CLAUDE.md"), false));
            }
            preferred = (!files.is_empty()).then_some(0);
            if !codex {
                files.extend(InstructionFile::candidate(
                    cwd.join(".claude/CLAUDE.md"),
                    false,
                ));
            }
            // Sans racine Git attestée, se limiter au dossier de lancement.
            if let Some(project) = cwd
                .ancestors()
                .take_while(|p| p.starts_with(&root))
                .find(|p| {
                    p.join(".git")
                        .symlink_metadata()
                        .is_ok_and(|m| m.is_dir() || m.is_file())
                })
            {
                for dir in cwd
                    .ancestors()
                    .take_while(|p| p.starts_with(project))
                    .skip(1)
                {
                    files.extend(InstructionFile::candidate(dir.join("AGENTS.md"), false));
                    if !codex {
                        files.extend(InstructionFile::candidate(dir.join("CLAUDE.md"), false));
                        files.extend(InstructionFile::candidate(
                            dir.join(".claude/CLAUDE.md"),
                            false,
                        ));
                    }
                }
            }
        }
        if let Some(profile) = profile {
            let path = profile.join("AGENTS.md");
            if !files.iter().any(|file| file.path == path) {
                files.extend(InstructionFile::candidate(path, true));
            }
        }
        (files, preferred)
    }
}
