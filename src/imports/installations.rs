use super::{Harness, Sources, sources::profiles};
use std::{
    env,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

impl Sources {
    pub(crate) fn installations(&self) -> Vec<Harness> {
        if self.initial().is_some() {
            return Vec::new();
        }
        let homes: Vec<_> = profiles().collect();
        let path = env::var_os("PATH").unwrap_or_default();
        detect(&homes, env::split_paths(&path))
    }
}

fn detect(homes: &[PathBuf], path: impl Iterator<Item = PathBuf>) -> Vec<Harness> {
    let mut directories = homes
        .iter()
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
        .collect::<Vec<_>>();
    directories.extend(path.filter(|dir| {
        dir.is_absolute()
            && (!dir.starts_with("/mnt/c/Users") || homes.iter().any(|home| dir.starts_with(home)))
    }));
    Harness::ALL
        .into_iter()
        .filter(|harness| {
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
                .iter()
                .any(|dir| names.iter().any(|name| executable(&dir.join(name))))
        })
        .collect()
}

fn executable(path: &Path) -> bool {
    path.metadata()
        .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::imports::Fixtures;
    use std::fs;

    #[test]
    fn executables_are_detected_without_reading_logs_or_running_tools() {
        let dir = Fixtures::new();
        let home = &dir.0;
        let bin = home.join(".local/bin");
        fs::create_dir_all(&bin).unwrap();
        fs::create_dir_all(home.join(".claude/projects")).unwrap();
        fs::write(home.join(".claude/projects/trace.jsonl"), "PROMPT_PRIVE").unwrap();
        let detect_here = || detect(std::slice::from_ref(home), [bin.clone()].into_iter());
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
        assert!(explicit.installations().is_empty());
    }
}
