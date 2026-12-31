use super::{AgentReplay, Harness, Palette, Projects, heading, library, list, row, time};
use crate::imports::activity::corrections::{Choice, Profile};
use crate::imports::activity::optimization::{
    Counts, Extension, Group, Measures, Pattern, Phase, Proof, Report, Selected, VERSION, Verdict,
};
use crate::ui::reader;
use gpui_kit::{
    Context, Div, Window,
    base::Button,
    component::{
        Disableable, Sizable, button,
        input::{Input, InputState},
    },
    div,
    prelude::*,
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

mod settings;

pub(super) struct Panel {
    pending: Option<Arc<AtomicBool>>,
    report: Option<(u8, Report)>,
    group: Option<usize>,
    session: Option<usize>,
    settings: settings::Reader,
}

impl Drop for Panel {
    fn drop(&mut self) {
        self.invalidate();
    }
}

impl Panel {
    pub(super) fn new(window: &mut Window, cx: &mut Context<AgentReplay>) -> Self {
        Self {
            pending: None,
            report: None,
            group: None,
            session: None,
            settings: settings::Reader::new(window, cx),
        }
    }

    pub(super) fn invalidate(&mut self) {
        if let Some(token) = self.pending.take() {
            token.store(true, Ordering::Relaxed);
        }
        self.report = None;
        self.group = None;
        self.session = None;
        self.settings.close();
    }

    fn analyze(view: &mut AgentReplay, cx: &mut Context<AgentReplay>) {
        let projects = view.projects.as_ref().unwrap();
        if view.loading() || projects.links.busy || projects.rows.is_empty() {
            return;
        }
        let browsers = view.all_browsers();
        let selection = projects
            .rows
            .iter()
            .map(|&(harness, session)| {
                let library = AgentReplay::browsers_for(browsers, harness)
                    .0
                    .library
                    .as_ref()
                    .unwrap();
                let root = &library.sessions[session];
                Selected {
                    harness,
                    session,
                    project: view.review_project(harness, root).map(str::to_owned),
                    day: time::local(root.activity_at(), &view.time_zone).map(|d| d.date()),
                    request: library
                        .extension_request(root, &root.id)
                        .with_hooks(Profile::new(view.preferences.as_deref(), harness, root)),
                }
            })
            .collect::<Vec<_>>();
        let token = Arc::new(AtomicBool::new(false));
        let panel = &mut view.projects.as_mut().unwrap().optimization;
        panel.invalidate();
        panel.pending = Some(token.clone());
        let cancel = token.clone();
        let read = cx.background_spawn(async move { (VERSION, Report::read(selection, &cancel)) });
        cx.spawn(async move |view, cx| {
            let result = read.await;
            let _ = view.update(cx, |view, cx| {
                let panel = &mut view.projects.as_mut().unwrap().optimization;
                if panel
                    .pending
                    .as_ref()
                    .is_some_and(|p| Arc::ptr_eq(p, &token))
                {
                    panel.pending = None;
                    panel.report = Some(result);
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn render(
        &self,
        projects: &Projects,
        view: &AgentReplay,
        cx: &Context<AgentReplay>,
    ) -> Div {
        let p = Palette::current(cx);
        let pending = self.pending.is_some();
        let dates = &projects.filters;
        let period = match (dates.from, dates.until) {
            (Some(from), Some(until)) => format!("{from} → {until}"),
            (Some(from), None) => format!("Depuis le {from}"),
            (None, Some(until)) => format!("Jusqu’au {until}"),
            _ => "Toute la période".into(),
        };
        let report = self
            .report
            .as_ref()
            .filter(|(version, _)| *version == VERSION);
        let mut content = div().flex().flex_col().gap_2().px_4().pb_4().child(
            row()
                .gap_2()
                .child(
                    button::Button::new("optimisation-run")
                        .small()
                        .outline()
                        .label(if pending { "Annuler" } else { "Analyser" })
                        .disabled(view.loading() || projects.links.busy)
                        .on_click(cx.listener(move |view, _, _, cx| {
                            if pending {
                                view.projects.as_mut().unwrap().optimization.invalidate();
                                cx.notify();
                            } else {
                                Self::analyze(view, cx);
                            }
                        })),
                )
                .child(p.note(period)),
        );
        if let Some((_, report)) = report {
            let summary = format!(
                "{} sessions observables sur {} · {} touchées par au moins un motif · Détecteurs v{VERSION}",
                report.observable,
                projects.rows.len(),
                report.affected
            );
            content = content.child(p.status("optimisation-summary", summary));
            if report.partial > 0 {
                content = content.child(p.note(format!("Couverture partielle pour {} sessions. Des événements manquent ou des appels OpenTelemetry ne peuvent pas être rapprochés avec certitude.",report.partial)));
            }
            if report.unreadable > 0 || report.incompatible > 0 {
                content = content.child(p.note(format!(
                    "{} sources illisibles ou modifiées · {} formats incompatibles",
                    report.unreadable, report.incompatible
                )));
            }
            if !report.corrections.is_empty() {
                content = content.child(heading("Repères par session"));
            }
            for (ix, marker) in report.corrections.iter().enumerate() {
                let root = &library(view.all_browsers(), marker.harness)[marker.session];
                let origin = if marker.choice == Some(Choice::Manual) {
                    "Marquage manuel".to_owned()
                } else {
                    format!(
                        "Détection · {} · {}",
                        marker.reason,
                        marker.choice.map_or("À examiner", Choice::label)
                    )
                };
                content = content.child(p.note(format!(
                    "{} · {} · {origin}",
                    marker.harness.label(),
                    root.id
                )));
                for (j, &(agent, location)) in marker.events.iter().enumerate() {
                    let thread = (marker.harness, marker.session, agent);
                    let who = agent.map_or_else(
                        || "Fil principal".to_owned(),
                        |a| format!("Sous-agent {}", root.agents[a].id),
                    );
                    let label = format!("{who} · Ligne {}", location.position);
                    content = content.child(
                        link(format!("optimisation-marker-{ix}-{j}"), label, p).on_click(
                            cx.listener(move |view, _, window, cx| {
                                view.open_proof(thread, location, window, cx)
                            }),
                        ),
                    );
                }
            }
            if report.groups.is_empty() {
                content =
                    content.child(p.note("Aucune extension identifiable dans cette sélection."));
            }
            for (ix, g) in report.groups.iter().enumerate() {
                let expanded = self.group == Some(ix);
                let label = format!(
                    "{} · {} · {}",
                    extension(&g.extension),
                    g.harness.label(),
                    g.project.as_deref().unwrap_or("Sans projet")
                );
                let frequency = if g.evaluable == 0 {
                    "Fréquence inconnue".into()
                } else {
                    format!(
                        "Sessions avec invocation · {} sur {}",
                        g.invoked, g.evaluable
                    )
                };
                let summary = format!(
                    "{frequency} · Sessions inconnues {} · Échecs attestés {}",
                    g.unknown, g.counts.failures.calls
                );
                content = content.child(
                    disclosure(
                        format!("optimisation-group-{ix}"),
                        label,
                        summary,
                        expanded,
                        p,
                    )
                    .on_click(cx.listener(move |view, _, _, cx| {
                        let panel = &mut view.projects.as_mut().unwrap().optimization;
                        panel.group = (!expanded).then_some(ix);
                        panel.session = None;
                        panel.settings.close();
                        cx.notify();
                    })),
                );
                if expanded {
                    content = content.child(self.details(g, view, cx, p));
                }
            }
        } else {
            content = content.child(p.note(if pending {
                "Lecture des journaux sélectionnés…"
            } else {
                "Analyse locale à la demande. Seules les sessions filtrées seront lues."
            }));
        }
        div().flex_1().min_h_0().child(reader::document(
            "optimisation-results",
            "Optimisation",
            content,
        ))
    }

    fn details(&self, g: &Group, view: &AgentReplay, cx: &Context<AgentReplay>, p: Palette) -> Div {
        let sessions = library(view.all_browsers(), g.harness);
        let mut detail = div().flex().flex_col().gap_1().pl_2();
        for (ix, session) in g.sessions.iter().enumerate() {
            let root = &sessions[session.index];
            let title = list::title(root, &view.time_zone);
            let expanded = self.session == Some(ix);
            let summary = counts(&session.counts, session.invocation_known);
            detail = detail.child(
                disclosure(
                    format!("optimisation-session-{ix}"),
                    format!("{title} · {}", root.id),
                    summary,
                    expanded,
                    p,
                )
                .on_click(cx.listener(move |view, _, _, cx| {
                    view.projects.as_mut().unwrap().optimization.session =
                        (!expanded).then_some(ix);
                    cx.notify();
                })),
            );
            if !expanded {
                continue;
            }
            for (index, proof) in session.proofs.iter().enumerate() {
                let thread = (g.harness, session.index, proof.agent);
                let location = proof.location;
                let who = proof.agent.map_or_else(
                    || "Fil principal".to_owned(),
                    |i| format!("Sous-agent {}", root.agents[i].id),
                );
                let at = location.at.map_or_else(
                    || format!("Ligne {}", location.position),
                    |at| time::precise(at, &view.time_zone),
                );
                let label = format!("{} · {who} · {at}", evidence(proof));
                detail = detail.child(
                    link(format!("optimisation-proof-{index}"), label, p).on_click(cx.listener(
                        move |view, _, window, cx| view.open_proof(thread, location, window, cx),
                    )),
                );
                if let Phase::Called(call) = proof.phase
                    && call.success == Some(false)
                {
                    if let Some(next) = call.recovery {
                        detail = detail.child(
                            link(
                                format!("optimisation-recovery-{index}"),
                                format!("Réussite liée · Ligne {}", next.position),
                                p,
                            )
                            .on_click(cx.listener(
                                move |view, _, window, cx| {
                                    view.open_proof(thread, next, window, cx)
                                },
                            )),
                        );
                    } else {
                        detail = detail.child(p.note("Aucune réussite liée attestée"));
                    }
                }
            }
            for (tool, a) in &session.assessments {
                detail = detail.child(p.note(format!(
                    "{} · Délai dépassé {} · Refus bloquant {} · Échec suivi d’une réussite {}",
                    tool.as_deref().unwrap_or("Motifs"),
                    verdict(a.timeout),
                    verdict(a.blocked),
                    verdict(a.recovered)
                )));
            }
        }
        detail = detail
            .child(heading("Observations"))
            .child(p.note(counts(&g.counts, g.evaluable > 0)))
            .child(p.note(measures("Appels", &g.counts.calls)));
        if g.counts.failures.calls > 0 {
            detail = detail.child(p.note(measures("Échecs", &g.counts.failures)))
                .child(p.note("Les durées cumulées ne mesurent ni une perte de temps actif ni un gain. Un échec ne détermine pas l’issue de la tâche."));
        }
        if g.unknown == 0 && g.trend.len() >= 2 {
            let mut days = g.trend.iter().rev();
            let (latest, (n, total)) = days.next().unwrap();
            let (previous, (before, base)) = days.next().unwrap();
            detail = detail.child(p.note(format!("Sessions avec invocation par jour de dernière activité · {previous} ({before}/{base}) → {latest} ({n}/{total})")));
        }
        if g.candidates > 0 {
            detail = detail.child(p.status("optimisation-potential", potential(g)));
        }
        for (tool, patterns) in &g.tools {
            if let Some(name) = tool {
                detail = detail
                    .child(heading(name.clone()))
                    .child(p.note(measures("Appels de l’outil", &patterns.counts.calls)));
                if patterns.counts.failures.calls > 0 {
                    detail = detail
                        .child(p.note(measures("Échecs de l’outil", &patterns.counts.failures)));
                }
            }
            for (name, unit, pattern) in [
                ("Délai dépassé", "appels en échec", &patterns.timeout),
                ("Refus bloquant", "refus", &patterns.blocked),
                (
                    "Échec suivi d’une réussite",
                    "échecs avec réussite liée",
                    &patterns.recovered,
                ),
            ] {
                detail = detail.child(p.note(frequency(name, unit, pattern)));
            }
        }
        detail
            .child(p.note("Une extension rarement appelée peut rester indispensable."))
            .child(self.settings.render(g, cx, p))
    }
}

fn link(id: String, label: String, p: Palette) -> Button {
    Button::new(id)
        .accessibility_label(label.clone())
        .w_full()
        .px_2()
        .py_1()
        .rounded_md()
        .border_1()
        .border_color(gpui_kit::transparent_black())
        .focus_visible(move |s| s.border_color(p.focus))
        .hover(move |s| s.bg(p.hover))
        .child(div().min_w_0().flex_1().child(label))
}

fn disclosure(id: String, title: String, summary: String, expanded: bool, p: Palette) -> Button {
    Button::new(id)
        .accessibility_label(format!("{title} · {summary}"))
        .aria_expanded(expanded)
        .w_full()
        .px_2()
        .py_1()
        .rounded_md()
        .border_1()
        .border_color(p.line)
        .when(expanded, |b| b.bg(p.selected))
        .focus_visible(move |s| s.border_color(p.focus))
        .hover(move |s| s.bg(p.hover))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(heading(format!("{} {title}", if expanded { "−" } else { "+" })).truncate())
                .child(p.note(summary)),
        )
}

fn extension(extension: &Extension) -> String {
    match extension {
        Extension::Mcp(n) => format!("Serveur MCP · {n}"),
        Extension::Skill(n) => format!("Skill · {n}"),
        Extension::Hook(n) => format!("Hook · {n}"),
        Extension::Agent(n) => format!("Agent · {n}"),
        Extension::Tool(n) => format!("Outil · {n}"),
    }
}

fn evidence(proof: &Proof) -> String {
    let action = match proof.phase {
        Phase::Available => "Disponible".to_owned(),
        Phase::Loaded(Some(n)) => format!("Chargement · {n} tokens"),
        Phase::Loaded(None) => "Chargement · volume inconnu".into(),
        Phase::Permission(Some(true)) => "Refus bloquant".into(),
        Phase::Permission(Some(false)) => "Autorisation accordée".into(),
        Phase::Permission(None) => "Autorisation sans décision attestée".into(),
        Phase::Called(c) => {
            let outcome = match c.success {
                Some(true) => "Réussite",
                Some(false) if c.timeout == Some(true) => "Échec · Délai dépassé",
                Some(false) => "Échec",
                None => "Invocation · Résultat inconnu",
            };
            let ms = c.millis.map_or(String::new(), |n| format!(" · {n} ms"));
            let cost = c.tokens.map_or(String::new(), |n| format!(" · {n} tokens"));
            format!("{outcome}{ms}{cost}")
        }
    };
    match &proof.tool {
        Some(tool) => format!("{tool} · {action}"),
        None => action,
    }
}

fn verdict(value: Verdict) -> &'static str {
    match value {
        Verdict::Observed => "observé",
        Verdict::Absent => "non observé",
        Verdict::Unknown => "indéterminé",
        Verdict::NotApplicable => "non applicable",
    }
}

fn counts(c: &Counts, known: bool) -> String {
    let attested = |n: usize| if n == 0 { "—".into() } else { n.to_string() };
    let calls = if known {
        c.calls.calls.to_string()
    } else {
        "inconnus".into()
    };
    let unknown = c.calls.calls - c.successes - c.failures.calls;
    let outcomes = |n: usize| {
        if known && (unknown == 0 || n > 0) {
            n.to_string()
        } else {
            "—".into()
        }
    };
    format!(
        "Annonces {} · Chargements {} · Appels {calls} · Réussites {} · Échecs {} · Sans résultat {unknown}",
        attested(c.available),
        attested(c.loaded),
        outcomes(c.successes),
        outcomes(c.failures.calls)
    )
}

fn measures(label: &str, m: &Measures) -> String {
    let time = if m.timed == 0 {
        "Durée inconnue".into()
    } else {
        format!("{} ms cumulées ({}/{})", m.millis, m.timed, m.calls)
    };
    let cost = if m.priced == 0 {
        "Coût inconnu".into()
    } else {
        format!("{} tokens attribués ({}/{})", m.tokens, m.priced, m.calls)
    };
    format!("{label} · {time} · {cost}")
}

fn frequency(name: &str, unit: &str, p: &Pattern) -> String {
    let recurrent = if p.observed >= 2 {
        " · récurrent"
    } else {
        ""
    };
    let coverage = if p.evaluated > 0 {
        format!("{} sessions sur {} évaluables", p.observed, p.evaluated)
    } else if p.unknown > 0 {
        "Aucune session évaluable".into()
    } else {
        return format!("{name} · Non applicable");
    };
    let suffix = if p.unknown == 1 { "" } else { "s" };
    format!(
        "{name}{recurrent} · {} {unit} · {coverage} · {} indéterminée{suffix}",
        p.events, p.unknown
    )
}

fn potential(g: &Group) -> String {
    if g.potential.is_empty() {
        return "Potentiel inconnu. Aucun chargement sans appel n’a de mesure isolable.".into();
    }
    let total = g.potential_tokens;
    let sum = if g.potential.len() <= 6 {
        g.potential
            .iter()
            .map(u64::to_string)
            .collect::<Vec<_>>()
            .join(" + ")
    } else {
        format!("somme de {} mesures", g.potential.len())
    };
    format!(
        "Si ces chargements sans appel étaient évitables, au plus {total} tokens de contexte potentiels ({sum} · {} sur {} chargements couverts).",
        g.potential.len(),
        g.candidates
    )
}
