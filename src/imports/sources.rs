use super::{
    Harness, Library, Session, Systems, antigravity, claude, codex, copilot,
    edition::Record,
    index::{self, Kind, Source},
    otel,
    profiles::Profiles,
};
use serde_json::Value;
use std::{
    env,
    fs::{self, File},
    io::{self, BufRead, BufReader, Read},
    path::{Path, PathBuf},
};

pub const USAGE: &str = "agent-replay [--copilot JOURNAL_OU_DOSSIER]... [--otel EXPORT.jsonl]... [--codex JOURNAL_OU_DOSSIER]... [--claude JOURNAL_OU_DOSSIER]... [--antigravity JOURNAL_OU_DOSSIER]...";

#[derive(Clone, Default)]
pub struct Sources {
    journals: Vec<PathBuf>,
    exports: Vec<PathBuf>,
    codex: Vec<PathBuf>,
    claude: Vec<PathBuf>,
    antigravity: Vec<PathBuf>,
    #[cfg(test)]
    pub(crate) test_cache: Option<PathBuf>,
}

impl Sources {
    pub fn parse(mut args: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut sources = Self::default();
        while let Some(flag) = args.next() {
            let paths = match flag.as_str() {
                "--copilot" => &mut sources.journals,
                "--otel" => &mut sources.exports,
                "--codex" => &mut sources.codex,
                "--claude" => &mut sources.claude,
                "--antigravity" => &mut sources.antigravity,
                _ => return Err(format!("Option inconnue. {USAGE}")),
            };
            let path = args
                .next()
                .filter(|s| !s.is_empty() && !s.starts_with("--"))
                .ok_or_else(|| format!("Chemin manquant pour {flag}. {USAGE}"))?;
            paths.push(local_path(&path));
        }
        Ok(sources)
    }

    pub fn initial(&self) -> Option<Harness> {
        if !self.codex.is_empty() {
            Some(Harness::Codex)
        } else if !self.journals.is_empty() || !self.exports.is_empty() {
            Some(Harness::Copilot)
        } else if !self.claude.is_empty() {
            Some(Harness::Claude)
        } else if !self.antigravity.is_empty() {
            Some(Harness::Antigravity)
        } else {
            None
        }
    }

    // L'autorisation vient des dossiers choisis au lancement ou du profil
    // qui contient réellement le journal. Le journal ne peut pas la définir.
    pub(super) fn instruction_roots(&self, journal: &Source) -> Option<(PathBuf, Option<PathBuf>)> {
        let codex = match journal.kind {
            Kind::Codex => true,
            Kind::Copilot => false,
            Kind::Claude | Kind::Antigravity | Kind::Export => return None,
        };
        if self.initial().is_some() {
            let inputs = if codex { &self.codex } else { &self.journals };
            let dir = inputs
                .iter()
                .filter_map(|p| std::path::absolute(p).ok())
                .find(|p| journal.path.starts_with(p) && p.is_dir())?;
            if codex && dir.ends_with(".codex") {
                return Some((dir.parent()?.to_owned(), Some(dir)));
            }
            if !codex && dir.ends_with(".copilot/session-state") {
                return Some((dir.parent()?.parent()?.to_owned(), None));
            }
            return Some((dir, None));
        }
        let profiles = Profiles::current(true);
        let harness = if codex {
            Harness::Codex
        } else {
            Harness::Copilot
        };
        let profile = profiles
            .bases(harness)
            .find(|p| journal.path.starts_with(p))?;
        let home = profiles
            .windows
            .filter(|p| profile.starts_with(p))
            .or(profiles.home)?;
        Some((home, codex.then_some(profile)))
    }

    pub fn open(self, harness: Harness) -> Library {
        let directory = self.cache_directory();
        self.open_in(harness, directory.as_deref())
    }

    fn cache_directory(&self) -> Option<PathBuf> {
        #[cfg(test)]
        if self.test_cache.is_some() {
            return self.test_cache.clone();
        }
        index::directory()
    }

    fn inputs(&self) -> impl Iterator<Item = &PathBuf> + Clone {
        self.journals
            .iter()
            .chain(&self.exports)
            .chain(&self.codex)
            .chain(&self.claude)
            .chain(&self.antigravity)
    }

    pub(crate) fn clear_cache(&self) -> io::Result<()> {
        let directory = self
            .cache_directory()
            .ok_or_else(|| io::Error::other("Cache introuvable"))?;
        self.clear_in(&directory)
    }

    pub(super) fn clear_in(&self, directory: &Path) -> io::Result<()> {
        let export = discovered_export();
        index::clear(directory, self.inputs().chain(&export))
    }

    #[cfg(test)]
    pub fn load(self, harness: Harness) -> Library {
        self.resolve(harness, None)
    }

    pub(super) fn open_in(self, harness: Harness, directory: Option<&Path>) -> Library {
        let mut library = self.resolve(harness, directory);
        for session in &mut library.sessions {
            session.release_diffs();
        }
        library
    }

    fn resolve(mut self, harness: Harness, directory: Option<&Path>) -> Library {
        let mut warnings = Vec::new();
        let discover = self.initial().is_none();
        let profiles = Profiles::current(discover);
        let installed = discover.then(|| profiles.installation(harness)).flatten();
        let mut title_roots = Vec::new();
        if discover {
            self.exports
                .extend(discovered_export().and_then(|p| profiles.export(p)));
            let mut directory = |p| profiles.directory(p, &mut warnings);
            match harness {
                Harness::Copilot => {
                    self.journals = profiles
                        .bases(harness)
                        .map(|p| p.join("session-state"))
                        .filter_map(directory)
                        .collect()
                }
                Harness::Codex => {
                    title_roots = profiles.bases(harness).filter_map(&mut directory).collect();
                    self.codex = title_roots
                        .iter()
                        .flat_map(|p| [p.join("sessions"), p.join("archived_sessions")])
                        .filter_map(directory)
                        .collect()
                }
                Harness::Claude => {
                    self.claude = profiles
                        .homes()
                        .map(|p| p.join(".claude/projects"))
                        .filter_map(directory)
                        .collect()
                }
                Harness::Antigravity => {
                    for brain in profiles
                        .homes()
                        .flat_map(|p| antigravity::roots(&p.join(".gemini")))
                    {
                        // Les journaux seuls n’autorisent aucune recherche de titres.
                        if installed.is_some_and(|s| s.contains(profiles.system(&brain))) {
                            title_roots.push(brain.clone());
                        }
                        self.antigravity.extend(directory(brain));
                    }
                }
            }
        }
        // Un fichier explicite n’autorise pas la lecture de ses voisins.
        let folders: &[PathBuf] = match harness {
            Harness::Copilot => &self.journals,
            Harness::Claude => &self.claude,
            Harness::Codex if !discover => &self.codex,
            _ => &[],
        };
        title_roots.extend(
            folders
                .iter()
                .filter(|p| p.is_dir())
                .filter_map(|p| std::path::absolute(p).ok()),
        );
        let cache = directory.and_then(|dir| index::entry(dir, harness, self.inputs()).ok());
        let journals = match harness {
            Harness::Codex => Some((Kind::Codex, codex::files(self.codex, &mut warnings))),
            Harness::Claude => Some((Kind::Claude, claude::files(self.claude, &mut warnings))),
            Harness::Antigravity => Some((
                Kind::Antigravity,
                antigravity::files(self.antigravity, &mut warnings),
            )),
            Harness::Copilot => None,
        };
        let files = if let Some((kind, paths)) = journals {
            paths
                .into_iter()
                .map(|path| Source::new(path, kind, &profiles))
                .collect()
        } else {
            let mut files = Vec::new();
            for path in self.journals {
                match journal_files(&path) {
                    Ok(paths) => files.extend(
                        paths
                            .into_iter()
                            .map(|p| Source::new(p, Kind::Copilot, &profiles)),
                    ),
                    Err(error) => warnings.push(format!("Dossier Copilot inaccessible ({error}).")),
                }
            }
            files.extend(
                self.exports
                    .into_iter()
                    .map(|p| Source::new(p, Kind::Export, &profiles)),
            );
            files
        };
        let mut library = index::open(cache, harness, files, warnings, &title_roots);
        if discover {
            library.installed = installed;
            library.windows_unavailable = profiles.wsl && profiles.windows.is_none();
        }
        library
    }
}

fn discovered_export() -> Option<PathBuf> {
    env::var("COPILOT_OTEL_FILE_EXPORTER_PATH")
        .ok()
        .filter(|path| !path.is_empty())
        .map(|path| local_path(&path))
}

// Un journal est autonome. Les exports se partagent les identités de trace,
// les liens de parenté et l'état de couverture des compteurs.
#[derive(Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Contribution {
    pub files: Vec<Source>,
    pub readable: Option<Systems>,
    pub sessions: Vec<Session>,
    pub warnings: Vec<String>,
    #[serde(skip)]
    pub failed: bool,
}

impl Contribution {
    pub(super) fn read(files: &[Source]) -> Self {
        let mut part = Self {
            files: files.to_vec(),
            ..Self::default()
        };
        let first = &files[0];
        let warnings = &mut part.warnings;
        let journal = match first.kind {
            Kind::Codex => codex::read(&first.path, warnings),
            Kind::Claude => claude::read(&first.path, warnings),
            Kind::Antigravity => antigravity::read(&first.path, warnings),
            Kind::Copilot => read_copilot(&first.path, warnings),
            Kind::Export => {
                part.read_exports();
                return part;
            }
        };
        part.readable = journal.is_ok().then_some(first.system);
        match journal {
            Ok(Some(mut session)) => {
                session.set_system(first.system);
                if !warnings.is_empty() {
                    session.mark_incomplete();
                }
                session.prepare();
                if first.kind != Kind::Copilot {
                    // Aucun export à rapprocher. Ne pas indexer les appels individuels.
                    session.stats.finish_calls();
                }
                part.sessions.push(session);
            }
            Ok(None) => {}
            Err(error) => part.failed = !first.confirmed_missing(&error),
        }
        part
    }

    fn read_exports(&mut self) {
        let mut traces = otel::Reader::default();
        for file in &self.files {
            traces.system = file.system;
            match import_while(&file.path, 0, &mut self.warnings, |span, _| {
                traces.push(span);
                true
            }) {
                Ok(()) => {
                    self.readable = Some(file.system.union(self.readable.unwrap_or_default()))
                }
                Err(error) => self.failed |= !file.confirmed_missing(&error),
            }
        }
        let incomplete = traces.has_unassigned_spans();
        self.sessions = traces.finish();
        if !self.warnings.is_empty() || incomplete {
            for session in &mut self.sessions {
                session.mark_incomplete();
            }
        }
        if self.readable.is_some() && self.sessions.is_empty() {
            self.warnings
                .push("Aucune session identifiable dans les exports OpenTelemetry.".into());
        } else if incomplete {
            self.warnings.push(
                "Certaines opérations OpenTelemetry n’ont pas pu être rattachées à une session unique."
                    .into(),
            );
        }
    }
}

fn read_copilot(path: &Path, warnings: &mut Vec<String>) -> io::Result<Option<Session>> {
    let mut reader = copilot::Reader::default();
    import_while(path, 0, warnings, |event, at| {
        reader.push(event, at);
        true
    })?;
    let session = reader.finish();
    if session.is_none() {
        warnings.push("Journal Copilot sans identifiant de session unique.".into());
    }
    Ok(session)
}

pub(crate) fn local_path(value: &str) -> PathBuf {
    let bytes = value.as_bytes();
    if bytes.len() > 2
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && matches!(bytes[2], b'/' | b'\\')
    {
        let drive = (bytes[0] as char).to_ascii_lowercase();
        return PathBuf::from(format!("/mnt/{drive}/{}", value[3..].replace('\\', "/")));
    }
    PathBuf::from(value)
}

fn journal_files(path: &Path) -> io::Result<Vec<PathBuf>> {
    if !path.is_dir() {
        return Ok(vec![path.to_owned()]);
    }
    let single = path.join("events.jsonl");
    if single.is_file() {
        return Ok(vec![single]);
    }
    let mut files = Vec::new();
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            let journal = entry.path().join("events.jsonl");
            if journal.is_file() {
                files.push(journal);
            }
        }
    }
    files.sort();
    Ok(files)
}

pub(super) fn import_while(
    path: &Path,
    file: usize,
    warnings: &mut Vec<String>,
    push: impl FnMut(&Value, Record) -> bool,
) -> io::Result<()> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    match read_file(path, file, push).inspect_err(|error| {
        warnings.push(format!("{name} illisible ({error})."));
    })? {
        0 => {}
        1 => warnings.push(format!("Une ligne ignorée dans {name}.")),
        n => warnings.push(format!("{n} lignes ignorées dans {name}.")),
    }
    Ok(())
}

pub(super) fn read_file(
    path: &Path,
    index: usize,
    push: impl FnMut(&Value, Record) -> bool,
) -> io::Result<usize> {
    if !path.symlink_metadata()?.is_file() {
        return Err(io::Error::other("fichier ordinaire requis"));
    }
    let file = File::open(path)?;
    let size = file.metadata()?.len();
    let mut input = file.take(size);
    let result = read_lines(BufReader::new(&mut input), index, push);
    #[cfg(test)]
    crate::ui::measurement::record_bytes(size - input.limit());
    result
}

pub(super) const LIMIT: u64 = 8 * 1024 * 1024;

pub(super) fn read_lines(
    mut reader: impl BufRead,
    file: usize,
    mut push: impl FnMut(&Value, Record) -> bool,
) -> io::Result<usize> {
    let mut line = Vec::new();
    let mut skipped = 0;
    let mut offset = 0;
    loop {
        line.clear();
        let n = reader
            .by_ref()
            .take(LIMIT + 1)
            .read_until(b'\n', &mut line)?;
        if n == 0 {
            return Ok(skipped);
        }
        let start = offset;
        offset += n as u64;
        if n as u64 > LIMIT {
            if !line.ends_with(b"\n") {
                offset += reader.skip_until(b'\n')? as u64;
            }
            skipped += 1;
            continue;
        }
        let bytes = line.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&line);
        if bytes.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        match serde_json::from_slice::<Value>(bytes) {
            Ok(value) if value.is_object() => {
                if !push(
                    &value,
                    Record {
                        file,
                        offset: start,
                        len: n,
                    },
                ) {
                    return Ok(skipped);
                }
            }
            _ => skipped += 1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arguments(args: &[&str]) -> Result<Sources, String> {
        Sources::parse(args.iter().map(|s| s.to_string()))
    }

    #[test]
    fn explicit_sources_merge_by_session_and_do_not_scan_home() {
        let library = arguments(&[
            "--copilot",
            "tests/fixtures/copilot",
            "--otel",
            "tests/fixtures/copilot/otel.jsonl",
            "--copilot",
            "tests/fixtures/copilot/events.jsonl",
        ])
        .unwrap()
        .load(Harness::Copilot);
        assert!(library.warnings.is_empty(), "{:?}", library.warnings);
        assert_eq!(library.sessions.len(), 2);
        let first = &library.sessions[0];
        assert_eq!(first.id, "exemple-facturation");
        assert!(first.native && first.otel);
        assert!(first.tools.invoked.contains("view"));
        assert!(first.tools.invoked.contains("apply_patch"));
        assert!(first.mcp.loaded.contains("projet"));
        assert_eq!(first.changes.len(), 2);
        let patch = first.changes[0].diff.as_deref().unwrap();
        assert!(patch.contains("+    prix * quantite"));
        assert!(!patch.contains("Modification effectuée"));
        assert!(first.changes[1].diff.is_none());
        let second = &library.sessions[1];
        assert!(second.otel && !second.native);
        assert!(second.skills.invoked.contains("documentation"));
        assert!(second.changes.is_empty() && second.tools.invoked.is_empty());
    }

    #[test]
    fn matches_rotated_exports_without_attributing_orphans() {
        let child = "tests/fixtures/copilot/otel-child.jsonl";
        let orphan = arguments(&["--otel", child])
            .unwrap()
            .load(Harness::Copilot);
        assert!(orphan.sessions.is_empty());
        assert_eq!(orphan.warnings.len(), 1);
        let merged = arguments(&[
            "--otel",
            child,
            "--otel",
            "tests/fixtures/copilot/otel.jsonl",
        ])
        .unwrap()
        .load(Harness::Copilot);
        assert!(merged.warnings.is_empty());
        assert_eq!(merged.sessions.len(), 2);
        let session = merged
            .sessions
            .iter()
            .find(|s| s.id == "exemple-relecture")
            .unwrap();
        assert!(session.tools.invoked.contains("grep"));
        assert_eq!(session.started_at, "2026-12-09T08:00:00Z");
        assert!(
            merged
                .sessions
                .iter()
                .find(|s| s.id == "exemple-facturation")
                .unwrap()
                .tools
                .invoked
                .contains("view")
        );
    }

    #[test]
    fn skips_an_oversized_record_and_resumes_at_the_next_line() {
        let mut bytes = vec![b' '; 8 * 1024 * 1024 + 1];
        bytes.extend_from_slice(b"{}\n{}\n");
        let mut count = 0;
        assert_eq!(
            read_lines(&bytes[..], 0, |_, _| {
                count += 1;
                true
            })
            .unwrap(),
            1
        );
        assert_eq!(count, 1);
    }

    #[test]
    fn malformed_lines_do_not_hide_valid_records_or_leak_data() {
        let mut count = 0;
        let input = b"\xef\xbb\xbf{}\r\n\nprivate invalid text\n{}\n{";
        assert_eq!(
            read_lines(&input[..], 0, |_, _| {
                count += 1;
                true
            })
            .unwrap(),
            2
        );
        assert_eq!(count, 2);
    }

    #[test]
    fn invalid_source_does_not_hide_the_other_import() {
        let library = arguments(&[
            "--otel",
            "tests/fixtures/copilot/missing.jsonl",
            "--copilot",
            "tests/fixtures/copilot/events.jsonl",
        ])
        .unwrap()
        .load(Harness::Copilot);
        assert_eq!(library.sessions.len(), 1);
        assert_eq!(library.warnings.len(), 1);
    }

    #[test]
    fn paths_and_arguments_are_explicit() {
        assert!(arguments(&["--otel"]).is_err());
        assert!(arguments(&["--copilot", "--otel"]).is_err());
        assert!(arguments(&["--run"]).is_err());
        assert_eq!(
            local_path(r"C:\Users\Jean Dupont\events.jsonl"),
            Path::new("/mnt/c/Users/Jean Dupont/events.jsonl")
        );
    }
}
