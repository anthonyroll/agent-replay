use std::collections::BTreeSet;

use super::{Change, diff::hunks_end, stats::Metric};

pub(super) fn totals(changes: &[Change]) -> [Metric; 3] {
    let mut paths = BTreeSet::new();
    let mut paths_partial = false;
    let mut lines_partial = false;
    let mut lines = None;
    for change in changes {
        paths.extend(change.paths.iter().map(String::as_str));
        let Some(raw) = change.diff.as_deref() else {
            paths_partial |= change.paths.is_empty();
            lines_partial = true;
            continue;
        };
        let mut found = false;
        let mut known = false;
        let patch: Vec<_> = raw.lines().collect();
        let mut i = 0;
        while i < patch.len() {
            if let Some(name) = patch[i].strip_prefix("*** Patch · ") {
                if change.paths.is_empty() {
                    paths.insert(name);
                }
                found = true;
                i += 1;
                let start = i;
                while i < patch.len() && !patch[i].starts_with("*** Patch · ") {
                    i += 1;
                }
                count_lines(lines.get_or_insert([0, 0]), &patch[start..i]);
                known = true;
            } else if let Some(old) = patch[i].strip_prefix("--- ")
                && let Some(new) = patch.get(i + 1).and_then(|line| line.strip_prefix("+++ "))
            {
                if change.paths.is_empty() {
                    paths.insert(diff_path(if old == "/dev/null" { new } else { old }));
                }
                found = true;
                i += 2;
            } else if patch[i].starts_with("@@ ") {
                // Seules les lignes du bloc validé comptent, même si leur texte ressemble à un en-tête.
                let Some(end) = hunks_end(&patch, i) else {
                    lines_partial = true;
                    break;
                };
                count_lines(lines.get_or_insert([0, 0]), &patch[i + 1..end]);
                known = true;
                i = end;
            } else {
                i += 1;
            }
        }
        paths_partial |= change.paths.is_empty() && (!found || change.partial);
        lines_partial |= change.partial || !known;
    }
    let files = if paths.is_empty() {
        Metric::default()
    } else {
        Metric::new(paths.len() as u64, paths_partial)
    };
    let [added, removed] = lines
        .map(|values| values.map(|n| Metric::new(n, lines_partial)))
        .unwrap_or_default();
    [files, added, removed]
}

fn count_lines(counts: &mut [u64; 2], lines: &[&str]) {
    for line in lines {
        match line.as_bytes().first() {
            Some(b'+') => counts[0] += 1,
            Some(b'-') => counts[1] += 1,
            _ => {}
        }
    }
}

fn diff_path(raw: &str) -> &str {
    let path = raw.split('\t').next().unwrap_or(raw).trim();
    path.strip_prefix("a/")
        .or_else(|| path.strip_prefix("b/"))
        .unwrap_or(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(paths: &[&str], diff: Option<&str>, partial: bool) -> Change {
        Change {
            record: None,
            context: Default::default(),
            label: String::new(),
            paths: paths.iter().map(|path| (*path).to_owned()).collect(),
            diff: diff.map(str::to_owned),
            partial,
        }
    }

    #[test]
    fn deduplicates_paths_and_counts_only_hunk_lines() {
        let changes = [
            change(
                &["src/a.rs"],
                Some("--- a/src/a.rs\n+++ b/src/a.rs\n@@ -1 +1 @@\n--- literal\n+++ literal\n"),
                false,
            ),
            change(
                &["src/a.rs", "src/b.rs"],
                Some("--- a/x\n+++ b/x\n@@ -1 +1 @@\n-old\n+new\n"),
                false,
            ),
        ];
        let [files, added, removed] = totals(&changes);
        assert_eq!(files, Metric::new(2, false));
        assert_eq!(added, Metric::new(2, false));
        assert_eq!(removed, Metric::new(2, false));
    }

    #[test]
    fn derives_paths_and_counts_proposal_patch_without_hunk_offsets() {
        let changes = [change(
            &[],
            Some("*** Patch · src/new.rs\n@@\n-old\n+new\n"),
            false,
        )];
        let [files, added, removed] = totals(&changes);
        assert_eq!(files, Metric::new(1, false));
        assert_eq!(added, Metric::new(1, false));
        assert_eq!(removed, Metric::new(1, false));
    }

    #[test]
    fn missing_and_incomplete_diffs_are_partial_or_unavailable() {
        let changes = [change(&["src/a.rs"], None, false)];
        let [files, added, removed] = totals(&changes);
        assert_eq!(files, Metric::new(1, false));
        assert_eq!(added, Metric::default());
        assert_eq!(removed, Metric::default());

        let changes = [change(
            &[],
            Some("--- a/a\n+++ b/a\n@@ -1 +1 @@\n-old"),
            true,
        )];
        let [files, added, removed] = totals(&changes);
        assert_eq!(files, Metric::new(1, true));
        assert_eq!(added, Metric::default());
        assert_eq!(removed, Metric::default());
    }
}
