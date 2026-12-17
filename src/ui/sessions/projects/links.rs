//! Les corrections appartiennent à l'état de travail. Ne jamais les appliquer aux imports.
use super::{AgentReplay, Harness, Project, Session, Worktrees, list, worktrees};
use gpui_kit::{AppContext, Context};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

type Overrides = BTreeMap<String, Option<String>>;

#[derive(Default)]
pub(super) struct Links {
    overrides: Overrides,
    pub(super) busy: bool,
    pub(super) error: Option<&'static str>,
}

impl Links {
    pub(super) fn root<'a>(&'a self, harness: Harness, s: &'a Session) -> Option<&'a str> {
        if !self.overrides.is_empty()
            && let Some(value) = self.overrides.get(&list::identity(harness, s))
        {
            return value.as_deref();
        }
        super::root(s)
    }

    pub(super) fn label(&self, harness: Harness, s: &Session) -> String {
        let origin = super::root(s);
        let label = if let Some(value) = self.overrides.get(&list::identity(harness, s)) {
            format!(
                "Rattachement manuel · {}",
                value.as_deref().unwrap_or("Sans projet")
            )
        } else {
            match origin {
                Some(path) => format!("{} · {path}", s.roots[path].field()),
                None if s.roots.is_empty() => "Sans projet · racine inconnue".into(),
                None => "Sans projet · rattachement ambigu".into(),
            }
        };
        match origin.and_then(worktrees::id) {
            Some(id) => format!("Worktree {id} · {label}"),
            None => label,
        }
    }

    pub(super) fn choice(&self, id: &str, trees: &Worktrees) -> Project {
        match self.overrides.get(id) {
            None => Project::All,
            Some(None) => Project::Unassigned,
            Some(Some(path)) => Project::Root(trees.project(path).to_owned()),
        }
    }

    pub(super) fn assign(&mut self, id: String, choice: &Project) {
        match choice {
            Project::All => {
                self.overrides.remove(&id);
            }
            Project::Unassigned => {
                self.overrides.insert(id, None);
            }
            Project::Root(path) => {
                self.overrides.insert(id, Some(path.clone()));
            }
        }
    }
}

impl AgentReplay {
    pub(super) fn sync_links(&mut self, save: bool, cx: &mut Context<Self>) {
        let links = &mut self.projects.as_mut().unwrap().links;
        let Some(path) = self
            .preferences
            .as_ref()
            .map(|p| p.with_file_name("projects.json"))
        else {
            if save {
                links.error = Some("Correction limitée à cette fenêtre.");
            }
            return;
        };
        links.busy = true;
        let values = save.then(|| links.overrides.clone());
        let task = cx.background_spawn(async move {
            if let Some(values) = values {
                write(path, &values)?;
                Ok(values)
            } else {
                read(&path)
            }
        });
        cx.spawn(async move |view, cx| {
            let result = task.await;
            let _ = view.update(cx, |view, cx| {
                let links = &mut view.projects.as_mut().unwrap().links;
                links.busy = false;
                match result {
                    Ok(values) => {
                        links.overrides = values;
                        links.error = None;
                        view.refresh_projects();
                        view.search_metadata(cx);
                    }
                    Err(_) if save => {
                        links.error =
                            Some("Enregistrement impossible. Correction limitée à cette fenêtre.")
                    }
                    Err(_) => {
                        links.error =
                            Some("Corrections locales illisibles. Modification désactivée.")
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

fn read(path: &Path) -> io::Result<Overrides> {
    match fs::read(path) {
        Ok(data) => Ok(serde_json::from_slice(&data)?),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Overrides::new()),
        Err(e) => Err(e),
    }
}

fn write(path: PathBuf, values: &Overrides) -> io::Result<()> {
    fs::create_dir_all(path.parent().unwrap())?;
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temp)?;
    let result = serde_json::to_writer(&mut file, values)
        .map_err(io::Error::other)
        .and_then(|_| file.flush())
        .and_then(|_| fs::rename(&temp, path));
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}
