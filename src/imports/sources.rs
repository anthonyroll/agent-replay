use super::{Harness, Library, codex, copilot, otel};
use serde_json::Value;
use std::{
    env,
    fs::{self, File},
    io::{self, BufRead, BufReader, Read},
    path::{Path, PathBuf},
};

pub const USAGE: &str = "agent-replay [--copilot JOURNAL_OU_DOSSIER]... [--otel EXPORT.jsonl]... [--codex JOURNAL_OU_DOSSIER]...";

#[derive(Clone, Default)]
pub struct Sources {
    journals: Vec<PathBuf>,
    exports: Vec<PathBuf>,
    codex: Vec<PathBuf>,
}

impl Sources {
    pub fn parse(mut args: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut sources = Self::default();
        while let Some(flag) = args.next() {
            let paths = match flag.as_str() {
                "--copilot" => &mut sources.journals,
                "--otel" => &mut sources.exports,
                "--codex" => &mut sources.codex,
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
        } else {
            None
        }
    }

    fn discover(&mut self) {
        let home = env::var_os("COPILOT_HOME")
            .filter(|value| !value.is_empty())
            .map(|value| local_path(&value.to_string_lossy()))
            .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".copilot")));
        if let Some(home) = home {
            self.journals.push(home.join("session-state"));
        }
        // Sous WSL, ne jamais parcourir les profils des autres utilisateurs de Windows.
        if let Ok(cwd) = env::current_dir()
            && let Some(profile) = windows_profile(&cwd)
        {
            self.journals.push(profile.join(".copilot/session-state"));
        }
        self.journals.retain(|p| p.is_dir());
        if let Ok(path) = env::var("COPILOT_OTEL_FILE_EXPORTER_PATH")
            && !path.is_empty()
        {
            self.exports.push(local_path(&path));
        }
    }

    pub fn load(mut self, harness: Harness) -> Library {
        if harness == Harness::Codex {
            if self.initial().is_none() {
                self.codex = codex::discover();
            }
            return codex::load(self.codex);
        }
        if self.initial().is_none() {
            self.discover();
        }
        let mut sessions = Vec::new();
        let mut warnings = Vec::new();
        for path in self.journals {
            match journal_files(&path) {
                Ok(files) => {
                    for file in files {
                        let mut reader = copilot::Reader::default();
                        let before = warnings.len();
                        if import(&file, &mut warnings, |event| reader.push(event)) {
                            if let Some(mut session) = reader.finish() {
                                if warnings.len() != before {
                                    session.mark_incomplete();
                                }
                                sessions.push(session);
                            } else {
                                warnings.push(
                                    "Journal Copilot sans identifiant de session unique.".into(),
                                );
                            }
                        }
                    }
                }
                Err(error) => warnings.push(format!("Dossier Copilot inaccessible ({error}).")),
            }
        }
        // Une rotation de l’export peut séparer un appel de la racine de sa trace.
        let mut traces = otel::Reader::default();
        let mut read_export = false;
        let before = warnings.len();
        for path in self.exports {
            read_export |= import(&path, &mut warnings, |span| traces.push(span));
        }
        let incomplete = traces.has_unassigned_spans();
        let mut imported = traces.finish();
        if warnings.len() != before || incomplete {
            for session in &mut imported {
                session.mark_incomplete();
            }
        }
        if read_export && imported.is_empty() {
            warnings.push("Aucune session identifiable dans les exports OpenTelemetry.".into());
        } else if incomplete {
            warnings.push("Certaines opérations OpenTelemetry n’ont pas pu être rattachées à une session unique.".into());
        }
        sessions.extend(imported);
        Library::collect(sessions, warnings)
    }
}

pub(super) fn windows_profile(cwd: &Path) -> Option<&Path> {
    let users = Path::new("/mnt/c/Users");
    cwd.ancestors().find(|p| p.parent() == Some(users))
}

pub(super) fn local_path(value: &str) -> PathBuf {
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

fn import(path: &Path, warnings: &mut Vec<String>, mut push: impl FnMut(&Value)) -> bool {
    import_while(path, warnings, |record| {
        push(record);
        true
    })
}

pub(super) fn import_while(
    path: &Path,
    warnings: &mut Vec<String>,
    push: impl FnMut(&Value) -> bool,
) -> bool {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    match read_file(path, push) {
        Err(error) => {
            warnings.push(format!("{name} illisible ({error})."));
            return false;
        }
        Ok(0) => {}
        Ok(1) => warnings.push(format!("Une ligne ignorée dans {name}.")),
        Ok(n) => warnings.push(format!("{n} lignes ignorées dans {name}.")),
    }
    true
}

fn read_file(path: &Path, push: impl FnMut(&Value) -> bool) -> io::Result<usize> {
    if !path.symlink_metadata()?.is_file() {
        return Err(io::Error::other("fichier ordinaire requis"));
    }
    let file = File::open(path)?;
    let size = file.metadata()?.len();
    let mut input = file.take(size);
    let result = read_lines(BufReader::new(&mut input), push);
    #[cfg(test)]
    crate::ui::measurement::record_bytes(size - input.limit());
    result
}

fn read_lines(mut reader: impl BufRead, mut push: impl FnMut(&Value) -> bool) -> io::Result<usize> {
    const LIMIT: u64 = 8 * 1024 * 1024;
    let mut line = Vec::new();
    let mut skipped = 0;
    loop {
        line.clear();
        let n = reader
            .by_ref()
            .take(LIMIT + 1)
            .read_until(b'\n', &mut line)?;
        if n == 0 {
            return Ok(skipped);
        }
        if n as u64 > LIMIT {
            if !line.ends_with(b"\n") {
                reader.skip_until(b'\n')?;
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
                if !push(&value) {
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
            read_lines(&bytes[..], |_| {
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
            read_lines(&input[..], |_| {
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
        assert_eq!(
            windows_profile(Path::new("/mnt/c/Users/Ada/code")),
            Some(Path::new("/mnt/c/Users/Ada"))
        );
        assert_eq!(windows_profile(Path::new("/home/ada/code")), None);
    }
}
