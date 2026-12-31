use super::{AgentReplay, Palette, Timeline, history, row};
use crate::{
    imports::{
        Harness,
        activity::corrections::{Choice, Hook, Profile, Review, State},
    },
    ui::{reader, time},
};
use gpui_kit::{
    Context, Div, Window,
    component::{Sizable, button::Button},
    div,
    prelude::*,
};
use std::sync::Arc;

#[derive(Default)]
pub(super) struct Panel {
    pub(super) open: bool,
    pending: Option<Arc<()>>,
    result: Option<(Profile, Review)>,
    error: Option<&'static str>,
}

#[derive(Clone, Copy)]
enum Action {
    Read,
    Set(Hook, State),
    Annotate(u64, Option<Choice>),
    Go(usize),
    Close,
}

pub(super) fn show(view: &mut AgentReplay, cx: &mut Context<AgentReplay>) {
    view.current_browser().timeline.hooks.open = true;
    update(view, Action::Read, cx);
}

fn update(view: &mut AgentReplay, action: Action, cx: &mut Context<AgentReplay>) {
    cx.notify();
    let preferences = view.preferences.clone();
    let b = view.current_browser();
    let harness = b.harness;
    let panel = &mut b.timeline.hooks;
    if panel.pending.is_some() {
        return;
    }
    let Some(library) = &b.library else { return };
    let root = &library.sessions[b.session];
    let thread = b.agent.map_or(root, |i| &root.agents[i]);
    let Some(profile) = Profile::new(preferences.as_deref(), harness, thread) else {
        panel.error = Some("Dossier de configuration local indisponible.");
        return;
    };
    let request = if b.timeline.exported {
        library.extension_request(thread, &root.id)
    } else {
        library.thread_activity_request(thread, &root.id)
    };
    let token = Arc::new(());
    panel.pending = Some(token.clone());
    panel.error = None;
    let task = cx.background_spawn(async move {
        match action {
            Action::Set(hook, state) => profile.configure(hook, state),
            Action::Annotate(key, choice) => profile.annotate(key, choice),
            _ => Ok(()),
        }
        .map_err(|_| "Enregistrement local impossible. Vérifiez les droits et le fichier.")?;
        let trace = request
            .with_hooks(Some(profile.clone()))
            .read()
            .ok_or("Journal indisponible ou modifié. Actualisez la bibliothèque.")?;
        Ok::<_, &'static str>((profile, trace.corrections))
    });
    cx.spawn(async move |view, cx| {
        let result = task.await;
        let _ = view.update(cx, |view, cx| {
            if !matches!(action, Action::Read) {
                view.changes.invalidate();
                if let Some(projects) = &mut view.projects {
                    projects.invalidate_optimization();
                }
            }
            let panel = &mut view.browser(harness).timeline.hooks;
            if panel
                .pending
                .as_ref()
                .is_some_and(|p| Arc::ptr_eq(p, &token))
            {
                panel.pending = None;
                match result {
                    Ok(data) => panel.result = Some(data),
                    Err(message) => panel.error = Some(message),
                }
                cx.notify();
            }
        });
    })
    .detach();
}

fn act(view: &mut AgentReplay, action: Action, window: &mut Window, cx: &mut Context<AgentReplay>) {
    let t = &mut view.current_browser().timeline;
    match action {
        Action::Go(i) => {
            let Some(trace) = &t.trace else { return };
            if i >= trace.events.len() {
                return;
            }
            t.history.journal = !trace.exchanges.groups.iter().any(|g| g.items.contains(&i));
            t.select(i);
            t.fold_history(history::Fold::Message(i), true);
        }
        Action::Close => {}
        _ => return update(view, action, cx),
    }
    t.hooks.open = false;
    window.focus(&view.detail_focus, cx);
    cx.notify();
}

fn button(id: String, label: &str, action: Action, cx: &Context<AgentReplay>) -> Button {
    Button::new(id)
        .small()
        .outline()
        .label(label.to_owned())
        .on_click(cx.listener(move |view, _, window, cx| act(view, action, window, cx)))
}

impl Panel {
    pub(super) fn render(
        &self,
        t: &Timeline,
        view: &AgentReplay,
        cx: &Context<AgentReplay>,
        p: Palette,
    ) -> Div {
        let mut body = div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .px_3()
            .gap_2()
            .child(
                row()
                    .gap_2()
                    .child(button("hooks-back".into(), "← Timeline", Action::Close, cx))
                    .child(button("hooks-read".into(), "Relire", Action::Read, cx))
                    .child(p.note("Repères de correction")),
            );
        if let Some(error) = self.error {
            body = body.child(p.note(error));
        }
        if self.pending.is_some() {
            return body.child(p.note("Lecture locale…"));
        }
        let Some((profile, review)) = &self.result else {
            return body;
        };
        let Some(trace) = &t.trace else { return body };
        let zone = &view.time_zone;
        let mut content = div().flex().flex_col().gap_2().pb_4();
        if let Some(e) = t.selected() {
            let key = profile.manual_key(e);
            let marked = review.markers.iter().any(|m| m.key == key);
            content = content.child(
                row()
                    .gap_2()
                    .child(button(
                        "hooks-manual".into(),
                        if marked {
                            "Enlever la marque"
                        } else {
                            "Marquer manuellement"
                        },
                        Action::Annotate(key, (!marked).then_some(Choice::Manual)),
                        cx,
                    ))
                    .child(p.note(history::summary(e, zone, false)).truncate()),
            );
        }
        if let Some(path) = &profile.project {
            content = content.child(p.status(
                "hooks-project",
                format!("{} · {path} · répertoire exact", profile.harness.label()),
            ));
            for &hook in profile.hooks() {
                let state = review.state(hook);
                let mut controls = row().gap_2().child(button(
                    format!("hooks-{hook:?}"),
                    match state {
                        State::Active => "Suspendre",
                        State::Paused => "Reprendre",
                        State::Off => "Activer",
                    },
                    Action::Set(
                        hook,
                        if state == State::Active {
                            State::Paused
                        } else {
                            State::Active
                        },
                    ),
                    cx,
                ));
                if state != State::Off {
                    controls = controls.child(button(
                        format!("hooks-remove-{hook:?}"),
                        "Retirer",
                        Action::Set(hook, State::Off),
                        cx,
                    ));
                }
                content = content.child(controls.child(p.note(format!(
                    "{} · {}",
                    hook.name(profile.harness),
                    hook.description()
                ))));
            }
            let setup = match profile.harness {
                Harness::Claude => {
                    ".claude/settings.local.json · async · python3 -IS /chemin/claude-hook.py"
                }
                Harness::Codex => {
                    ".codex/hooks.json · async · python3 -IS /chemin/claude-hook.py codex"
                }
                Harness::Copilot => {
                    ".github/hooks/agent-replay.json · timeoutSec 2 · python3 -IS /chemin/claude-hook.py copilot NOM_DU_HOOK"
                }
                Harness::Antigravity => unreachable!(),
            };
            content = content
                .child(p.note("Activez le hook puis ajoutez sa commande aux réglages locaux du projet. Voir les exemples dans docs/usage.md."))
                .child(p.note(setup))
                .child(p.note("Suspendre arrête les dépôts. Après Retirer, supprimez la commande."))
                .child(p.note("Dépôt local · heure, type, session et identifiant d’appel si disponible. Aucun texte collecté. Les choix humains restent hors index et hors export."));
        } else {
            content = content.child(p.note("Source incompatible · ouvrez une session principale native Codex, Copilot CLI ou Claude Code sous Linux ou WSL avec un seul répertoire identifié. Marquage manuel disponible."));
        }
        if review.coverage.is_empty() {
            content = content.child(p.note("Couverture inconnue · aucun relevé rapproché."));
        }
        for c in review.coverage.values() {
            content = content.child(p.note(format!(
                "{} · {} relevé(s) rapproché(s) · {} → {}",
                c.hook.name(profile.harness),
                c.count,
                time::precise(c.first.into(), zone),
                time::precise(c.last.into(), zone)
            )));
        }
        if review.incomplete {
            content = content.child(p.note("Données locales incomplètes ou illisibles."));
        }
        content = content.child(p.note("Sans relevé correspondant, demande unique, erreur comparable ou diff suffisant, le motif reste inconnu. Une répétition peut être intentionnelle."));
        for (index, m) in review.markers.iter().enumerate() {
            let label = m.choice.map_or("À examiner", Choice::label);
            let source = if m.choice == Some(Choice::Manual) {
                "Manuel"
            } else {
                "Détection"
            };
            content = content.child(p.note(format!("{source} · {} · {label}", m.reason)));
            let mut links = row().gap_2().flex_wrap();
            for (j, &i) in m.events.iter().enumerate() {
                let Some(event) = trace.events.get(i) else {
                    continue;
                };
                let label = if j == 2 {
                    "Réussite"
                } else if event.agent.is_some() {
                    "Sous-agent"
                } else {
                    "Fil"
                };
                links = links.child(button(
                    format!("hook-event-{index}-{j}"),
                    &format!("{label} · n° {}", event.position),
                    Action::Go(i),
                    cx,
                ));
            }
            if m.choice != Some(Choice::Manual) {
                for (id, label, choice) in [
                    ("confirm", "Confirmer", Choice::Confirm),
                    ("dismiss", "Écarter", Choice::Dismiss),
                ] {
                    links = links.child(button(
                        format!("hook-{id}-{index}"),
                        if m.choice == Some(choice) {
                            "Annuler le choix"
                        } else {
                            label
                        },
                        Action::Annotate(m.key, (m.choice != Some(choice)).then_some(choice)),
                        cx,
                    ));
                }
            }
            content = content.child(links);
        }
        body.child(div().flex_1().min_h_0().child(reader::document(
            "hooks-content",
            "Repères de correction",
            content,
        )))
    }
}
