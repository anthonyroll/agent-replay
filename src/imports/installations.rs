use super::{Harness, Systems, profiles::Profiles};
use std::{env, os::unix::fs::PermissionsExt, path::PathBuf};

impl Profiles {
    pub(super) fn installation(&self, harness: Harness) -> Option<Systems> {
        let path = env::var_os("PATH").unwrap_or_default();
        detect(self, harness, env::split_paths(&path))
    }
}

fn detect(
    profiles: &Profiles,
    harness: Harness,
    path: impl Iterator<Item = PathBuf>,
) -> Option<Systems> {
    let directories = profiles
        .homes()
        .flat_map(|home| {
            [
                ".local/bin",
                "AppData/Roaming/npm",
                "AppData/Local/agy/bin",
                "AppData/Local/Microsoft/WindowsApps",
                "AppData/Local/Programs/Antigravity",
                "AppData/Local/Programs/Antigravity IDE",
                "AppData/Local/Programs/Codex",
            ]
            .map(|dir| home.join(dir))
        })
        .chain(path);
    let names: &[&str] = match harness {
        Harness::Codex => &["codex", "codex.exe", "codex.cmd", "Codex.exe"],
        Harness::Copilot => &["copilot", "copilot.exe", "copilot.cmd"],
        Harness::Claude => &["claude", "claude.exe", "claude.cmd"],
        Harness::Antigravity => &[
            "agy",
            "agy.exe",
            "antigravity",
            "Antigravity.exe",
            "Antigravity IDE.exe",
        ],
    };
    directories
        .filter(|dir| profiles.installation_path(dir))
        .flat_map(|dir| names.iter().map(move |name| dir.join(name)))
        .filter_map(|path| {
            let meta = path.metadata().ok()?;
            if !meta.is_file() || meta.permissions().mode() & 0o111 == 0 {
                return None;
            }
            // Un lien Linux vers un exécutable Windows ne vaut pas deux installations.
            let target = path.canonicalize().ok()?;
            profiles
                .installation_path(&target)
                .then(|| profiles.system(&target))
        })
        .reduce(Systems::union)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::imports::{Fixtures, Sources};
    use std::fs;

    #[test]
    fn executables_are_detected_without_reading_logs_or_running_tools() {
        let dir = Fixtures::new();
        let home = &dir.0;
        let bin = home.join(".local/bin");
        fs::create_dir_all(&bin).unwrap();
        fs::create_dir_all(home.join(".claude/projects")).unwrap();
        fs::write(home.join(".claude/projects/trace.jsonl"), "PROMPT_PRIVE").unwrap();
        let profiles = Profiles {
            home: Some(home.clone()),
            windows: None,
            wsl: false,
            automatic: true,
        };
        let detect_here = || {
            Harness::ALL
                .into_iter()
                .filter(|h| detect(&profiles, *h, [bin.clone()].into_iter()).is_some())
                .collect::<Vec<_>>()
        };
        assert!(detect_here().is_empty());
        for (i, name) in ["copilot", "codex", "claude", "agy"]
            .into_iter()
            .enumerate()
        {
            let file = bin.join(name);
            fs::write(&file, "simulation").unwrap();
            assert_eq!(detect_here().len(), i);
            fs::set_permissions(&file, fs::Permissions::from_mode(0o700)).unwrap();
            assert_eq!(detect_here(), Harness::ALL[..=i]);
        }
        let explicit =
            Sources::parse(["--claude".into(), bin.to_string_lossy().into_owned()].into_iter())
                .unwrap();
        assert!(explicit.load(Harness::Claude).installed.is_none());
    }
}
