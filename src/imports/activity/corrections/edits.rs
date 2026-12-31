//! Compléments éphémères pour les éditions confirmées du lecteur natif.
use crate::imports::{Change, Harness, claude, codex::changes, copilot};
use serde_json::Value;
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct Edits {
    confirmed: HashMap<(Option<usize>, usize), Edit>,
    proposals: HashMap<(Option<usize>, String), Edit>,
}

pub(super) struct Edit {
    pub path: String,
    diff: Option<String>,
}

impl Edit {
    fn single(change: Change) -> Option<Self> {
        let [path] = change.paths.as_slice() else {
            return None;
        };
        Some(Self {
            path: path.clone(),
            diff: change.diff,
        })
    }

    // Conserver les lignes de contexte et les positions des deux faces. Un
    // apply_patch sans plages chiffrées permet seulement de repérer le fichier.
    fn face(&self, old: bool) -> Option<Vec<(u64, Vec<&str>)>> {
        let diff = self.diff.as_deref()?;
        if diff.lines().filter(|l| l.starts_with("--- ")).count() != 1
            || diff.lines().filter(|l| l.starts_with("+++ ")).count() != 1
        {
            return None;
        }
        let mut hunks: Vec<(u64, Vec<&str>)> = Vec::new();
        for line in diff.lines() {
            if let Some(header) = line.strip_prefix("@@ -") {
                let (before, rest) = header.split_once(" +")?;
                let (after, _) = rest.split_once(" @@")?;
                let range = if old { before } else { after };
                hunks.push((range.split(',').next()?.parse().ok()?, Vec::new()));
            } else if let Some((_, lines)) = hunks.last_mut() {
                if !line.starts_with([' ', '+', '-']) {
                    return None;
                }
                if !line.starts_with(if old { '+' } else { '-' }) {
                    lines.push(&line[1..]);
                }
            }
        }
        (!hunks.is_empty()).then_some(hunks)
    }

    pub fn reversed_by(&self, next: &Self) -> Option<bool> {
        let before = self.face(true)?;
        let after = self.face(false)?;
        let updated = next.face(false)?;
        if before == after || after == updated || after != next.face(true)? {
            return None;
        }
        Some(before == updated)
    }
}

impl Edits {
    pub fn get(&self, agent: Option<usize>, position: usize) -> Option<&Edit> {
        self.confirmed.get(&(agent, position))
    }

    pub fn capture(
        &mut self,
        harness: Harness,
        agent: Option<usize>,
        position: usize,
        event: &Value,
    ) {
        let edit = match harness {
            Harness::Claude => {
                let Some([result]) = event["message"]["content"].as_array().map(Vec::as_slice)
                else {
                    return;
                };
                if result["type"] != "tool_result" {
                    return;
                }
                event["toolUseResult"]["filePath"]
                    .as_str()
                    .map(|path| Edit {
                        path: path.into(),
                        diff: claude::patch(event),
                    })
            }
            Harness::Copilot if event["type"] == "tool.execution_complete" => {
                copilot::change(&event["data"], None).and_then(Edit::single)
            }
            Harness::Codex => self.codex(agent, event),
            _ => None,
        };
        if let Some(edit) = edit {
            self.confirmed.insert((agent, position), edit);
        }
    }

    fn codex(&mut self, agent: Option<usize>, event: &Value) -> Option<Edit> {
        let data = &event["payload"];
        let key = || Some((agent, data["call_id"].as_str()?.to_owned()));
        let changes = match (event["type"].as_str()?, data["type"].as_str()) {
            ("response_item", Some("function_call" | "custom_tool_call"))
                if data["name"] == "apply_patch" && data["namespace"].is_null() =>
            {
                let mut edit = Edit::single(changes::proposal(data)?)?;
                edit.diff = None;
                self.proposals.insert(key()?, edit);
                return None;
            }
            ("response_item", Some("function_call_output" | "custom_tool_call_output")) => {
                // Seule la présence d'une édition confirmée dans la trace
                // autorise ensuite l'utilisation de cette proposition.
                return self.proposals.remove(&key()?);
            }
            ("event_msg", Some("patch_apply_end")) => &data["changes"],
            ("event_msg", Some("item_completed")) => &data["item"]["changes"],
            ("item.completed", _) => &event["item"]["changes"],
            _ => return None,
        };
        Edit::single(changes::file_change(changes)?)
    }
}
