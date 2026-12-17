use super::{AgentReplay, Hit, LIMIT, Run, Search, Target, list};
use crate::ui::{Palette, heading, row, time};
use gpui_kit::{
    Context, Div, Focusable, Role, ScrollStrategy, TestSupportExt,
    component::{
        Sizable,
        button::Button,
        input::{self, Input},
        scroll::ScrollableElement,
    },
    div,
    prelude::*,
    rems, uniform_list,
};
use std::ops::Range;

impl Hit {
    fn item(&self, view: &AgentReplay, p: Palette) -> list::Item {
        let b = AgentReplay::browsers_for(view.all_browsers(), self.harness).0;
        let s = &b.library.as_ref().unwrap().sessions[self.session];
        let title = list::title(s, &view.time_zone);
        let kind = self.target.label();
        let mut source = format!("{} · {} · {}", self.harness.label(), s.source(), s.id);
        if let Some(parent) = &s.parent_id {
            source.push_str(&format!(" · Parent {parent}"));
        }
        if let Some(ix) = self.agent {
            source.push_str(&format!(" · Sous-agent {}", s.agents[ix].id));
        }
        let stamp = match self.target {
            Target::Event(_, location) => location.at.map_or_else(
                || "Sans date".into(),
                |at| time::precise(at, &view.time_zone),
            ),
            _ => {
                let (date, at) = time::activity(s.activity_at(), &view.time_zone);
                format!("{date} {at}")
            }
        };
        let description = format!("{source} · {stamp}");
        let content = div()
            .h(rems(5.))
            .px_3()
            .flex()
            .flex_col()
            .justify_center()
            .child(
                row()
                    .gap_3()
                    .child(heading(kind).w(rems(7.)).flex_shrink_0())
                    .child(heading(title.clone()).flex_1().min_w_0().truncate()),
            )
            .child(
                div()
                    .truncate()
                    .when(matches!(kind, "Commande" | "Erreur" | "Fichier"), |s| {
                        s.font_family("JetBrains Mono").text_size(rems(0.875))
                    })
                    .child(self.excerpt.clone()),
            )
            .child(p.note(description.clone()).truncate());
        list::Item {
            id: format!(
                "hit-{}-{:?}-{:?}",
                list::identity(self.harness, s),
                self.agent,
                self.target
            ),
            label: format!("{kind} · {title} · {} · {description}", self.excerpt),
            selected: false,
            content,
        }
    }
}

impl Run {
    fn status(&self, loading: bool) -> String {
        if loading {
            return "Actualisation des bibliothèques…".into();
        }
        if self.query.is_empty() {
            return "Saisissez un titre, un projet, un fichier, un skill, un serveur MCP ou une règle.".into();
        }
        let count = self.hits.len();
        let mut status = if self.stopped() {
            format!("Recherche annulée · {count} résultats partiels")
        } else if self.running() {
            let phase = if self.content_start.is_some() {
                "Journaux"
            } else {
                "Métadonnées"
            };
            format!(
                "{phase}… {}/{} sessions · {count} résultats",
                self.done,
                self.scope.len()
            )
        } else if count == 0 {
            "Aucun résultat dans les sources parcourues.".into()
        } else if count == 1 {
            "1 résultat".into()
        } else {
            format!("{count} résultats")
        };
        if self.limited {
            status.push_str(&format!(
                " · Limite de {LIMIT} atteinte, précisez la recherche"
            ));
        }
        if self.partial {
            status.push_str(" · Sources incomplètes ou indisponibles");
        }
        if self.unavailable != 0 {
            status.push_str(&format!(" · {} sessions non parcourues", self.unavailable));
        }
        status
    }
}

impl Search {
    pub(in crate::ui) fn render(&self, view: &AgentReplay, cx: &Context<AgentReplay>) -> Div {
        let p = Palette::current(cx);
        let mut body = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(
                row()
                    .px_5()
                    .pt_4()
                    .gap_3()
                    .child(heading("Recherche locale"))
                    .child(
                        div().flex_1().min_w_0().child(
                            Input::new(&self.input)
                                .id("global-search")
                                .aria_label("Rechercher dans les sessions"),
                        ),
                    )
                    .child(
                        Button::new("search-close")
                            .outline()
                            .small()
                            .label("Fermer")
                            .tooltip("Fermer la recherche (Échap)")
                            .on_click(cx.listener(|v, _, window, cx| v.close_search(window, cx))),
                    ),
            )
            .child(
                row()
                    .px_5()
                    .py_2()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(p.status("global-status", self.run.status(view.loading()))),
                    )
                    .when(self.run.running(), |bar| {
                        bar.child(
                            Button::new("search-cancel")
                                .small()
                                .outline()
                                .label("Annuler")
                                .on_click(
                                    cx.listener(|v, _, window, cx| v.cancel_search(window, cx)),
                                ),
                        )
                    })
                    .when(
                        self.run.can_read(),
                        |bar| {
                            bar.child(
                                Button::new("search-content")
                                    .small()
                                    .outline()
                                    .label("Inclure les journaux")
                                    .on_click(
                                        cx.listener(|v, _, window, cx| {
                                            v.search_content(window, cx)
                                        }),
                                    ),
                            )
                        },
                    ),
            )
            .child(
                p.note(if self.run.content_start.is_some() {
                    "Métadonnées, consignes ouvertes, commandes, erreurs et conversations"
                } else {
                    "Journaux non parcourus · Incluez-les pour chercher dans les commandes, erreurs et conversations."
                })
                .px_5()
                .pb_2(),
            );
        if !self.run.hits.is_empty() {
            body = body.child(self.results(cx, p));
        }
        body.capture_action(cx.listener(|v, _: &input::Escape, window, cx| {
            cx.stop_propagation();
            v.close_search(window, cx);
        }))
        .capture_action(cx.listener(|v, _: &input::MoveUp, _, cx| v.move_hit("up", cx)))
        .capture_action(cx.listener(|v, _: &input::MoveDown, _, cx| v.move_hit("down", cx)))
    }

    fn results(&self, cx: &Context<AgentReplay>, p: Palette) -> Div {
        let count = self.run.hits.len();
        let rows = uniform_list(
            "global-rows",
            count,
            cx.processor(move |view, range: Range<usize>, window, cx| {
                let search = view.search.as_ref().unwrap();
                let focused = search.input.focus_handle(cx).is_focused(window);
                range
                    .map(|ix| {
                        let mut item = search.run.hits[ix].item(view, p);
                        item.selected = search.cursor == ix;
                        let button = item.button(ix, count, search.cursor, focused, p).on_click(
                            cx.listener(move |v, _, window, cx| v.open_hit(ix, window, cx)),
                        );
                        div().px_2().py_0p5().child(button)
                    })
                    .collect()
            }),
        )
        .track_scroll(&self.scroll)
        .size_full();
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .id("global-results")
                    .test_support()
                    .role(Role::ListBox)
                    .aria_label("Résultats de recherche")
                    .size_full()
                    .child(rows),
            )
            .vertical_scrollbar(&self.scroll)
    }
}

impl AgentReplay {
    fn move_hit(&mut self, key: &str, cx: &mut Context<Self>) {
        cx.stop_propagation();
        let Some(search) = &mut self.search else {
            return;
        };
        let count = search.run.hits.len();
        if count > 0
            && let Some(next) = list::destination(key, &search.scroll, search.cursor, count)
        {
            search.cursor = next;
            search.scroll.scroll_to_item(next, ScrollStrategy::Nearest);
            cx.notify();
        }
    }
}
