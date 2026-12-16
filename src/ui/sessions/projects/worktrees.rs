//! Résolution purement lexicale des chemins importés, y compris Windows sous WSL.
use std::collections::{BTreeMap, BTreeSet};

const SEPARATORS: [char; 2] = ['/', '\\'];

pub(super) fn name(path: &str) -> &str {
    let trimmed = path.trim_end_matches(SEPARATORS);
    match trimmed.rsplit_once(SEPARATORS) {
        Some((_, name)) => name,
        None => path,
    }
}

enum Target<'a> {
    Codex { home: &'a str, repo: &'a str },
    Parent(&'a str),
}

fn parse(path: &str) -> Option<(&str, Target<'_>)> {
    let path = path.trim_end_matches(SEPARATORS);
    let (parent, leaf) = path.rsplit_once(SEPARATORS)?;
    let (prefix, folder) = parent.rsplit_once(SEPARATORS)?;
    let (base, kind) = prefix.rsplit_once(SEPARATORS)?;
    if matches!(leaf, "." | "..") {
        return None;
    }
    match (kind, folder) {
        (".claude", "worktrees") if !base.is_empty() => Some((leaf, Target::Parent(base))),
        ("worktrees", id) if !matches!(id, "" | "." | "..") => {
            let (home, ".codex") = base.rsplit_once(SEPARATORS)? else {
                return None;
            };
            Some((id, Target::Codex { home, repo: leaf }))
        }
        _ => None,
    }
}

pub(super) fn id(path: &str) -> Option<&str> {
    parse(path).map(|(id, _)| id)
}

#[derive(Default)]
pub(super) struct Worktrees {
    aliases: BTreeMap<String, String>,
    counts: BTreeMap<String, usize>,
}

impl Worktrees {
    pub(super) fn group(roots: &BTreeSet<&str>) -> Self {
        let mut groups = Self::default();
        let mut projects = BTreeMap::<_, BTreeSet<_>>::new();
        let mut codex = BTreeMap::<_, Vec<_>>::new();
        for &path in roots {
            let project = match parse(path) {
                Some((_, Target::Codex { home, repo })) => {
                    codex.entry((home, repo)).or_default().push(path);
                    continue;
                }
                Some((_, Target::Parent(root))) => {
                    groups.add(path, root);
                    root
                }
                None => path,
            };
            projects.entry(name(project)).or_default().insert(project);
        }

        for ((home, repo), paths) in codex {
            let mut candidates = projects
                .get(repo)
                .into_iter()
                .flatten()
                .copied()
                .filter(|path| {
                    path.strip_prefix(home)
                        .is_some_and(|rest| rest.starts_with(SEPARATORS))
                });
            // Sans racine principale, le premier chemin trié reste une cible de correction réelle.
            let project = candidates.next().unwrap_or(paths[0]);
            let ambiguous = candidates.next().is_some();
            for path in paths {
                groups.add(path, if ambiguous { path } else { project });
            }
        }
        groups
    }

    fn add(&mut self, path: &str, project: &str) {
        if path != project {
            self.aliases.insert(path.to_owned(), project.to_owned());
        }
        *self.counts.entry(project.to_owned()).or_default() += 1;
    }

    pub(super) fn project<'a>(&'a self, path: &'a str) -> &'a str {
        self.aliases.get(path).map_or(path, String::as_str)
    }

    pub(super) fn count(&self, project: &str) -> usize {
        self.counts.get(project).copied().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_names_keep_drive_roots_and_ignore_trailing_separators() {
        assert_eq!(name(r"C:\projets\atelier\"), "atelier");
        assert_eq!(name("/projets/été/"), "été");
        assert_eq!(name(r"C:\"), r"C:\");
        assert_eq!(name("/"), "/");
    }

    #[test]
    fn codex_groups_are_scoped_to_the_profile_and_need_an_unambiguous_root() {
        let a = "/home/a/.codex/worktrees/1234/atelier";
        let b = "/home/a/.codex/worktrees/refonte/atelier";
        let other = "/home/ab/projets/atelier";
        let main = "/home/a/projets/atelier";
        let copy = "/home/a/archive/atelier";
        let orphaned = Worktrees::group(&BTreeSet::from([b, a, other]));
        assert_eq!(orphaned.project(b), a);
        assert_eq!(orphaned.count(a), 2);
        assert_eq!(orphaned.project(other), other);
        let known = Worktrees::group(&BTreeSet::from([a, b, main, other]));
        assert_eq!(known.project(a), main);
        assert_eq!(known.project(b), main);
        assert_eq!(known.count(main), 2);
        let ambiguous = Worktrees::group(&BTreeSet::from([a, b, main, copy]));
        for path in [a, b, main, copy] {
            assert_eq!(ambiguous.project(path), path);
        }
    }

    #[test]
    fn only_managed_worktree_layouts_imply_an_association() {
        let root = "/projets/atelier";
        let branch = "/projets/atelier/.claude/worktrees/documentation";
        let groups = Worktrees::group(&BTreeSet::from([branch]));
        assert_eq!(id(branch), Some("documentation"));
        assert_eq!(groups.project(branch), root);
        assert_eq!(groups.count(root), 1);
        assert_eq!(id("/projets/worktrees/refonte/atelier"), None);
        assert_eq!(id("/home/a/.codex/worktrees/refonte/atelier/src"), None);
        assert_eq!(id("/home/a/.codex/worktrees/../atelier"), None);
    }
}
