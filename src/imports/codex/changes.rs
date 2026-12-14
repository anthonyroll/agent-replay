use serde_json::Value;

use super::super::{
    Change,
    diff::{file_name, hunks_end, sanitize_label},
};

fn label(path: &str) -> Option<String> {
    let name = sanitize_label(file_name(path.trim()));
    (!name.is_empty()).then_some(name)
}

#[derive(Default)]
struct Files {
    names: Vec<String>,
    paths: Vec<String>,
    patches: Vec<String>,
    missing: bool,
}

impl Files {
    fn push(&mut self, path: &str, change: &Value) {
        let Some(name) = label(path) else {
            self.missing = true;
            return;
        };
        let kind = change["type"]
            .as_str()
            .or_else(|| change["kind"].as_str())
            .or_else(|| change["kind"]["type"].as_str());
        let target = change["move_path"]
            .as_str()
            .or_else(|| change["kind"]["move_path"].as_str())
            .and_then(label);
        let new_name = target.as_deref().unwrap_or(&name);
        self.paths.push(path.trim().to_owned());
        let patch = match kind {
            Some("update") => change["unified_diff"]
                .as_str()
                .or_else(|| change["diff"].as_str())
                .and_then(|d| update(&name, new_name, d)),
            Some("add" | "delete") => change["content"]
                .as_str()
                .map(|content| whole_file(&name, content, kind == Some("add"))),
            _ => None,
        };
        self.names.push(if target.is_some() {
            format!("{name} → {new_name}")
        } else {
            name
        });
        if let Some(patch) = patch {
            self.patches.push(patch);
        }
    }

    fn finish(self) -> Option<Change> {
        if self.names.is_empty() {
            return None;
        }
        Some(Change {
            record: None,
            context: Default::default(),
            label: self.names.join(", "),
            paths: self.paths,
            partial: !self.patches.is_empty()
                && (self.missing || self.names.len() != self.patches.len()),
            diff: (!self.patches.is_empty()).then(|| self.patches.join("\n")),
        })
    }
}

pub(in crate::imports) fn file_change(changes: &Value) -> Option<Change> {
    let mut files = Files::default();
    if let Some(map) = changes.as_object() {
        for (path, change) in map {
            files.push(path, change);
        }
    } else if let Some(list) = changes.as_array() {
        for entry in list {
            files.push(entry["path"].as_str().unwrap_or_default(), entry);
        }
    }
    files.finish()
}

fn update(old: &str, new: &str, diff: &str) -> Option<String> {
    let lines: Vec<_> = diff.lines().collect();
    let start = lines.iter().position(|line| line.starts_with("@@ "))?;
    let end = hunks_end(&lines, start)?;
    if lines[end..].iter().any(|line| !line.trim().is_empty()) {
        return None;
    }
    Some(format!(
        "--- a/{old}\n+++ b/{new}\n{}\n",
        lines[start..end].join("\n")
    ))
}

fn whole_file(name: &str, content: &str, add: bool) -> String {
    use std::fmt::Write;
    let n = content.lines().count();
    let (mut diff, prefix) = if add {
        (format!("--- /dev/null\n+++ b/{name}\n"), '+')
    } else {
        (format!("--- a/{name}\n+++ /dev/null\n"), '-')
    };
    if n > 0 {
        if add {
            let _ = writeln!(diff, "@@ -0,0 +1,{n} @@");
        } else {
            let _ = writeln!(diff, "@@ -1,{n} +0,0 @@");
        }
        for line in content.lines() {
            let _ = writeln!(diff, "{prefix}{line}");
        }
        if !content.ends_with('\n') {
            diff.push_str("\\ No newline at end of file\n");
        }
    }
    diff
}

// Certains rollouts CLI conservent uniquement l’appel direct apply_patch et
// sa réponse. Ne lire que le format de patch, jamais une commande shell ou JS.
pub(in crate::imports) fn proposal(call: &Value) -> Option<Change> {
    let args = call["arguments"]
        .as_str()
        .and_then(|s| serde_json::from_str::<Value>(s).ok());
    let patch = call["input"]
        .as_str()
        .or_else(|| args.as_ref()?["input"].as_str())?;
    let mut lines = patch.trim_end().lines();
    if lines.next()? != "*** Begin Patch" || lines.next_back()? != "*** End Patch" {
        return None;
    }
    let mut files = Files::default();
    let mut lines = lines.peekable();
    while let Some(header) = lines.next() {
        let (op, path) = header.split_once(": ")?;
        if !matches!(op, "*** Update File" | "*** Add File" | "*** Delete File") {
            return None;
        }
        let name = label(path)?;
        files.paths.push(path.trim().to_owned());
        let mut body = Vec::new();
        while let Some(&line) = lines.peek() {
            if line.starts_with("*** ") && line != "*** End of File" {
                break;
            }
            lines.next();
            if line == "*** End of File" {
                break;
            }
            if !line.starts_with(['+', '-', ' ']) && !line.starts_with("@@") {
                return None;
            }
            body.push(line);
        }
        files.names.push(name.clone());
        if body.iter().any(|l| l.starts_with(['+', '-'])) {
            files
                .patches
                .push(format!("*** Patch · {name}\n{}\n", body.join("\n")));
        }
    }
    files.finish()
}

pub(super) fn confirmed(output: &Value) -> bool {
    let Some(raw) = output.as_str() else {
        return false;
    };
    let decoded = serde_json::from_str::<Value>(raw).ok();
    let summary = if let Some(result) = &decoded {
        if result["metadata"]["exit_code"] != 0 {
            return false;
        }
        result["output"].as_str().unwrap_or_default()
    } else if raw.starts_with("Exit code: 0\n") {
        raw.split_once("\nOutput:\n").map_or("", |(_, body)| body)
    } else {
        raw
    };
    summary.starts_with("Success. Updated the following files:")
}
