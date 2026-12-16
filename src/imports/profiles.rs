use super::{Harness, sources::local_path};
use std::{
    collections::BTreeSet,
    env, fs,
    path::{Component, Path, PathBuf},
};

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
pub(crate) enum Systems {
    #[default]
    Unknown,
    Wsl,
    Windows,
    Both,
    Linux,
}

impl Systems {
    pub(super) fn union(self, other: Self) -> Self {
        match (self, other) {
            (Self::Unknown, system) | (system, Self::Unknown) => system,
            (a, b) if a == b => a,
            _ => Self::Both,
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Unknown => "Système inconnu",
            Self::Wsl => "WSL",
            Self::Windows => "Windows",
            Self::Both => "WSL + Windows",
            Self::Linux => "Linux",
        }
    }
}

pub(super) struct Profiles {
    pub home: Option<PathBuf>,
    pub windows: Option<PathBuf>,
    pub wsl: bool,
    pub automatic: bool,
}

fn drives() -> PathBuf {
    #[cfg(test)]
    if let Some(path) = env::var_os("AGENT_REPLAY_TEST_DRIVES") {
        return path.into();
    }
    "/mnt".into()
}

fn variable(name: &str) -> Option<PathBuf> {
    env::var(name)
        .ok()
        .filter(|v| !v.is_empty())
        .map(|v| local_path(&v))
}

fn windows_account(path: &Path) -> Option<&Path> {
    let relative = path.strip_prefix(drives()).ok()?;
    let mut parts = relative.iter();
    let drive = parts.next()?.as_encoded_bytes();
    if drive.len() != 1
        || !drive[0].is_ascii_alphabetic()
        || !parts.next()?.eq_ignore_ascii_case("Users")
        || relative.components().any(|c| c == Component::ParentDir)
    {
        return None;
    }
    parts.next()?;
    path.ancestors().nth(parts.count())
}

// Seuls les emplacements propres au compte servent d'indices. Un projet ou
// un répertoire quelconque du PATH n'autorise jamais la lecture d'un profil.
fn windows_home() -> Option<PathBuf> {
    let mut candidates = BTreeSet::new();
    for (name, suffix) in [
        ("USERPROFILE", ""),
        ("LOCALAPPDATA", "AppData/Local"),
        ("APPDATA", "AppData/Roaming"),
    ] {
        if let Some(path) = variable(name)
            && let Some(account) = windows_account(&path)
            && path == account.join(suffix)
        {
            candidates.insert(account.to_owned());
        }
    }
    for dir in env::split_paths(&env::var_os("PATH").unwrap_or_default()) {
        if let Some(account) = windows_account(&dir)
            && dir == account.join("AppData/Local/Microsoft/WindowsApps")
        {
            candidates.insert(account.to_owned());
        }
    }
    if candidates.len() != 1 {
        return None;
    }
    let home = candidates.pop_first()?;
    if home.canonicalize().ok()? != home {
        return None;
    }
    fs::read_dir(&home).ok()?;
    Some(home)
}

impl Profiles {
    pub fn current(automatic: bool) -> Self {
        let wsl = env::var_os("WSL_DISTRO_NAME").is_some() || env::var_os("WSL_INTEROP").is_some();
        Self {
            home: env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute()),
            windows: (automatic && wsl).then(windows_home).flatten(),
            wsl,
            automatic,
        }
    }

    pub fn system(&self, path: &Path) -> Systems {
        let mounted = path
            .strip_prefix(drives())
            .ok()
            .and_then(|p| p.iter().next())
            .is_some_and(|p| matches!(p.as_encoded_bytes(), [b'a'..=b'z' | b'A'..=b'Z']));
        if self.wsl && mounted {
            Systems::Windows
        } else if self.automatic
            || self
                .home
                .as_ref()
                .is_some_and(|home| path.starts_with(home))
        {
            if self.wsl {
                Systems::Wsl
            } else {
                Systems::Linux
            }
        } else {
            Systems::Unknown
        }
    }

    pub fn permits(&self, path: &Path) -> bool {
        !self.wsl
            || (!path.components().any(|c| c == Component::ParentDir)
                && windows_account(path)
                    .is_none_or(|account| self.windows.as_deref() == Some(account)))
    }

    // Contrôler aussi les liens intermédiaires avant d'énumérer un dossier
    // ou d'ouvrir l'export configuré. Le fichier lui-même doit rester ordinaire.
    pub fn directory(&self, path: PathBuf, warnings: &mut Vec<String>) -> Option<PathBuf> {
        if !self.wsl {
            return path.is_dir().then_some(path);
        }
        if !self.permits(&path) {
            return None;
        }
        match path.canonicalize() {
            Ok(real) => (self.permits(&real) && real.is_dir()).then_some(real),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(_) => {
                warnings.push(format!(
                    "Dossier de sessions inaccessible · {}",
                    self.system(&path).label()
                ));
                None
            }
        }
    }

    pub fn export(&self, path: PathBuf) -> Option<PathBuf> {
        if !self.wsl {
            return Some(path);
        }
        let path = std::path::absolute(path).ok()?;
        if !self.permits(&path) {
            return None;
        }
        let parent = path.parent()?.canonicalize().ok()?;
        self.permits(&parent)
            .then_some(parent.join(path.file_name()?))
    }

    pub fn homes(&self) -> impl Iterator<Item = &PathBuf> {
        self.home.iter().chain(&self.windows)
    }

    pub fn bases(&self, harness: Harness) -> impl Iterator<Item = PathBuf> {
        let (name, dir) = match harness {
            Harness::Codex => ("CODEX_HOME", ".codex"),
            Harness::Copilot => ("COPILOT_HOME", ".copilot"),
            _ => unreachable!(),
        };
        let local = variable(name).or_else(|| self.home.as_ref().map(|p| p.join(dir)));
        local
            .into_iter()
            .chain(self.windows.as_ref().map(move |p| p.join(dir)))
    }
}
