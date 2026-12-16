use super::{Palette, Session, heading, list, models};
use gpui_kit::{
    App, FocusHandle, FontWeight, RenderOnce, Role, TestSupportExt, Window, anchored, base::Button,
    deferred, div, prelude::*, rems,
};

pub(super) fn session_title(session: &Session, zone: &jiff::tz::TimeZone) -> impl IntoElement {
    let text = list::title(session, zone);
    let container = div().flex_1().min_w_0();
    if session.title.is_some() {
        container.text_lg().child(title("session-title", text))
    } else {
        container.child(
            heading(text.clone())
                .id("session-title")
                .test_support()
                .role(Role::Heading)
                .aria_label(text)
                .truncate(),
        )
    }
}

pub(super) fn model(session: &Session, compact: bool, p: Palette) -> impl IntoElement {
    let names = models(session);
    let label = match session.models.len() {
        0 => "Modèle non renseigné".into(),
        1 => format!("Modèle · {names}"),
        _ => format!("Modèles · {names}"),
    };
    let text = if !compact {
        label.clone()
    } else if session.models.is_empty() {
        "Modèle —".into()
    } else {
        names
    };
    p.note(text)
        .id("session-model")
        .test_support()
        .role(Role::Status)
        .aria_label(label)
        .max_w(rems(if compact { 6. } else { 14. }))
        .truncate()
}

pub(super) fn title(id: impl Into<String>, text: String) -> WithDetail {
    let id = id.into();
    WithDetail {
        button: Button::new(id.clone())
            .role(Role::Heading)
            .w_full()
            .min_w_0()
            .child(
                div()
                    .min_w_0()
                    .font_weight(FontWeight::SEMIBOLD)
                    .truncate()
                    .child(text.clone()),
            ),
        id,
        detail: text,
    }
}

struct Interaction {
    focus: FocusHandle,
    hover: bool,
}

// Le même texte sert au lecteur d’écran et à l’infobulle, au clavier comme à la souris.
#[derive(gpui_kit::IntoElement)]
pub(super) struct WithDetail {
    pub(super) id: String,
    pub(super) button: Button,
    pub(super) detail: String,
}

impl RenderOnce for WithDetail {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = Palette::current(cx);
        let state =
            window.use_keyed_state(format!("detail-{}", self.id), cx, |_, cx| Interaction {
                focus: cx.focus_handle().tab_stop(true),
                hover: false,
            });
        let focused = state.read(cx).focus.is_focused(window);
        let show = focused || state.read(cx).hover;
        let focus = state.read(cx).focus.clone();
        let text = self.detail;
        self.button
            .track_focus(&focus)
            .accessibility_label(text.clone())
            .rounded_sm()
            .border_1()
            .border_color(if focused {
                p.focus
            } else {
                gpui_kit::transparent_black()
            })
            .hover(move |s| s.bg(p.hover))
            .on_hover(move |inside, window, cx| {
                state.update(cx, |s, _| s.hover = *inside);
                window.refresh();
            })
            .when(show, |b| {
                b.child(deferred(
                    anchored().snap_to_window().child(
                        div()
                            .id(format!("exact-{}", self.id))
                            .test_support()
                            .role(gpui_kit::Role::Status)
                            .aria_label(text.clone())
                            .bg(p.panel)
                            .border_1()
                            .border_color(p.line)
                            .rounded_md()
                            .px_2()
                            .py_1()
                            .text_sm()
                            .text_color(p.text)
                            .text_left()
                            .line_height(rems(1.25))
                            .max_w(rems(42.))
                            .child(text),
                    ),
                ))
            })
    }
}
