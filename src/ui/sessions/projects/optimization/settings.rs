use super::{
    AgentReplay, Context, Div, Extension, Group, Harness, Input, InputState, Palette, Window,
    button, div, heading, row,
};
use crate::imports::{InstructionFile, local_path};
use gpui_kit::{
    Entity, SharedString,
    component::{Disableable, Sizable},
    prelude::*,
};
use std::io::Read;

pub(super) struct Reader {
    path: Entity<InputState>,
    content: Option<SharedString>,
    pending: bool,
    revision: u64,
}

impl Reader {
    pub(super) fn new(window: &mut Window, cx: &mut Context<AgentReplay>) -> Self {
        Self {
            path: cx.new(|cx| InputState::new(window, cx).placeholder("Chemin local absolu")),
            content: None,
            pending: false,
            revision: 0,
        }
    }

    pub(super) fn close(&mut self) {
        self.content = None;
        self.pending = false;
        self.revision += 1;
    }

    fn open(&mut self, cx: &mut Context<AgentReplay>) {
        let path = self.path.read(cx).value().trim().to_owned();
        self.close();
        self.pending = true;
        let revision = self.revision;
        let task = cx.background_spawn(async move { read(&path) });
        cx.spawn(async move |view, cx| {
            let text = task.await;
            let _ = view.update(cx, |view, cx| {
                let reader = &mut view.projects.as_mut().unwrap().optimization.settings;
                if reader.revision == revision {
                    reader.pending = false;
                    reader.content = Some(
                        text.unwrap_or_else(|| {
                            "Fichier local inaccessible, non textuel ou supérieur à 256 Kio.".into()
                        })
                        .into(),
                    );
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn render(&self, g: &Group, cx: &Context<AgentReplay>, p: Palette) -> Div {
        let path = match (g.harness, &g.extension) {
            (Harness::Copilot, Extension::Mcp(_)) => "~/.copilot/mcp-config.json",
            (Harness::Copilot, Extension::Hook(_)) => ".github/hooks/",
            (Harness::Copilot, Extension::Agent(_)) => ".github/agents/",
            (Harness::Copilot, Extension::Skill(_)) => ".github/skills/",
            (Harness::Copilot, _) => "~/.copilot/config.json",
            (Harness::Codex, Extension::Skill(_)) => ".agents/skills/",
            (Harness::Codex, _) => "~/.codex/config.toml",
            (Harness::Claude, Extension::Mcp(_)) => ".mcp.json",
            (Harness::Claude, _) => ".claude/settings.json",
            (Harness::Antigravity, Extension::Mcp(_)) => ".agents/mcp_config.json",
            (Harness::Antigravity, _) => ".agents/",
        };
        let check = if g.tools.values().any(|t| t.blocked.observed > 0) {
            "Vérifiez les autorisations de l’action refusée."
        } else if g.tools.values().any(|t| t.timeout.observed > 0) {
            "Comparez le délai configuré aux durées des tentatives."
        } else {
            "Vérifiez si le chargement est nécessaire pour ce projet."
        };
        let opened = self.content.is_some();
        let controls = row()
            .gap_2()
            .child(
                div().min_w_0().flex_1().child(
                    Input::new(&self.path)
                        .small()
                        .id("optimisation-path")
                        .aria_label("Fichier de réglages")
                        .disabled(self.pending || opened),
                ),
            )
            .child(
                button::Button::new("optimisation-file")
                    .small()
                    .outline()
                    .label(if opened { "Fermer" } else { "Lire le fichier" })
                    .disabled(self.pending)
                    .on_click(cx.listener(move |view, _, _, cx| {
                        let reader = &mut view.projects.as_mut().unwrap().optimization.settings;
                        if opened {
                            reader.close()
                        } else {
                            reader.open(cx)
                        }
                        cx.notify();
                    })),
            );
        div()
            .flex()
            .flex_col()
            .gap_1()
            .mt_2()
            .child(heading("Vérification manuelle"))
            .child(p.note(format!("{check} Réglages possibles · {path}")))
            .child(controls)
            .when_some(self.content.clone(), |d, text| d.child(div().child(text)))
    }
}

// Le chemin vient exclusivement du champ de saisie. Aucune résolution depuis
// les événements, aucune interprétation du contenu ou des références du fichier.
fn read(input: &str) -> Option<String> {
    const LIMIT: u64 = 256 * 1024;
    if input.starts_with("//") || input.contains(char::is_control) {
        return None;
    }
    let path = local_path(input);
    if !path.is_absolute() {
        return None;
    }
    let file = InstructionFile {
        path,
        global: false,
    }
    .open()?;
    let mut text = String::new();
    file.take(LIMIT + 1).read_to_string(&mut text).ok()?;
    (text.len() <= LIMIT as usize && !text.contains('\0')).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_manually_selected_regular_file_is_read_as_plain_text() {
        let dir = crate::imports::Fixtures::new();
        let file = dir.0.join("settings.json");
        let body = r#"{"command":"ne-pas-executer","include":"https://example.invalid"}"#;
        std::fs::write(&file, body).unwrap();
        let link = dir.0.join("link");
        std::os::unix::fs::symlink(&file, &link).unwrap();
        assert_eq!(read(file.to_str().unwrap()).as_deref(), Some(body));
        assert_eq!(std::fs::read_to_string(file).unwrap(), body);
        for rejected in [
            link.to_str().unwrap(),
            "https://example.invalid",
            "//machine/share",
            "settings.json",
        ] {
            assert!(read(rejected).is_none());
        }
    }
}
