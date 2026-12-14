use super::{
    Change, Library, Session,
    codex::changes,
    copilot,
    index::{Kind, Source},
    sources::LIMIT,
};
use serde_json::Value;
use std::{fs::File, os::unix::fs::FileExt};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(super) struct Record {
    pub file: usize,
    pub offset: u64,
    pub len: usize,
}

impl Change {
    pub(super) fn at(mut self, record: Record) -> Self {
        self.record = self.diff.is_some().then_some(record);
        self
    }
}

impl Session {
    pub(super) fn release_diffs(&mut self) {
        for change in &mut self.changes {
            change.diff = None;
        }
        for agent in &mut self.agents {
            agent.release_diffs();
        }
    }
}

pub(crate) struct DiffRequest {
    source: Source,
    record: Record,
    label: String,
    partial: bool,
}

impl Library {
    pub(crate) fn diff_request(&self, change: &Change) -> Option<DiffRequest> {
        let record = change.record?;
        Some(DiffRequest {
            source: self.files.get(record.file)?.clone(),
            record,
            label: change.label.clone(),
            partial: change.partial,
        })
    }
}

impl DiffRequest {
    pub(crate) fn read(self) -> Option<String> {
        // Une position n'identifie une édition que dans la version indexée du journal.
        if self.record.len as u64 > LIMIT || !self.source.unchanged() {
            return None;
        }
        let file = File::open(&self.source.path).ok()?;
        let mut bytes = vec![0; self.record.len];
        file.read_exact_at(&mut bytes, self.record.offset).ok()?;
        #[cfg(test)]
        crate::ui::measurement::record_bytes(bytes.len() as u64);
        let event: Value =
            serde_json::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes)).ok()?;
        let payload = &event["payload"];
        let edit = match (self.source.kind, event["type"].as_str()?) {
            (Kind::Copilot, "tool.execution_complete") => {
                copilot::change(&event["data"], Some(self.label.clone()))
            }
            (Kind::Codex, "response_item") => changes::proposal(payload),
            (Kind::Codex, "item.completed") => changes::file_change(&event["item"]["changes"]),
            (Kind::Codex, "event_msg") if payload["type"] == "item_completed" => {
                changes::file_change(&payload["item"]["changes"])
            }
            (Kind::Codex, "event_msg") if payload["type"] == "patch_apply_end" => {
                changes::file_change(&payload["changes"])
            }
            _ => None,
        }?;
        if edit.label != self.label || edit.partial != self.partial || !self.source.unchanged() {
            return None;
        }
        edit.diff
    }
}
