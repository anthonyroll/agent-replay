use super::{
    Change, Library, Session,
    codex::changes,
    copilot,
    index::{Kind, Source},
    sources::LIMIT,
};
use serde_json::Value;
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    os::unix::fs::FileExt,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(super) struct Record {
    pub file: usize,
    pub offset: u64,
    pub len: usize,
}

#[derive(Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(super) enum Identity {
    Call(String),
    Anonymous(u64),
}

impl Change {
    pub(crate) fn call_id(&self) -> Option<&str> {
        match self.identity.as_ref()? {
            Identity::Call(id) => Some(id),
            Identity::Anonymous(_) => None,
        }
    }

    pub(super) fn identify(&self, id: Option<&str>, stamp: Option<&str>) -> Identity {
        if let Some(id) = id {
            return Identity::Call(id.to_owned());
        }
        // Sans identifiant, distinguer deux éditions du même fichier même si
        // leur position change. Seule l'empreinte sert à retrouver la sélection.
        let mut hash = DefaultHasher::new();
        (stamp, &self.paths, &self.label, &self.diff, self.partial).hash(&mut hash);
        Identity::Anonymous(hash.finish())
    }

    pub(crate) fn same_edit(&self, other: &Self) -> bool {
        self.identity.is_some() && self.identity == other.identity
    }

    pub(super) fn at(mut self, record: Record) -> Self {
        self.record = self.diff.is_some().then_some(record);
        self
    }
}

impl Session {
    // L'ordre de découverte peut changer sans que l'édition ait changé.
    pub(super) fn locate_in(&mut self, file: usize) {
        self.journal = self.native.then_some(file);
        for change in &mut self.changes {
            if let Some(record) = &mut change.record {
                record.file = file;
            }
        }
        for agent in &mut self.agents {
            agent.locate_in(file);
        }
    }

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
        if self.record.len as u64 > LIMIT {
            return None;
        }
        let file = self.source.open_unchanged()?;
        let mut bytes = vec![0; self.record.len];
        file.read_exact_at(&mut bytes, self.record.offset).ok()?;
        #[cfg(test)]
        crate::ui::measurement::record_bytes(bytes.len() as u64);
        let event: Value =
            serde_json::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes)).ok()?;
        let payload = &event["payload"];
        let edit = match (self.source.kind, event["type"].as_str()?) {
            (Kind::Antigravity, "CODE_ACTION") => {
                let mut change = super::file_edit(&self.label);
                change.diff = super::antigravity::patch(&event, &self.label);
                Some(change)
            }
            (Kind::Claude, "user") => {
                let mut change = super::file_edit(event["toolUseResult"]["filePath"].as_str()?);
                change.diff = super::claude::patch(&event);
                Some(change)
            }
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
