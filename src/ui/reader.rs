use gpui_kit::{
    App, Div, Hsla, KeyDownEvent, ScrollHandle, SharedString, Stateful, TestSupportExt, Window,
    component::scroll::ScrollableElement, div, prelude::*, transparent_black,
};

use super::theme::Palette;

/// La zone de lecture et sa barre de défilement partagent le même repère.
pub(super) fn document(
    id: impl Into<SharedString>,
    label: &'static str,
    content: Div,
) -> impl IntoElement {
    Document {
        id: id.into(),
        label,
        content,
    }
}

#[derive(gpui_kit::IntoElement)]
struct Document {
    id: SharedString,
    label: &'static str,
    content: Div,
}

impl RenderOnce for Document {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (scroll, handle) = window
            .use_keyed_state(self.id.clone(), cx, |_, cx| {
                (ScrollHandle::new(), cx.focus_handle().tab_stop(true))
            })
            .read(cx)
            .clone();
        region(
            self.id,
            self.label,
            &scroll,
            &handle,
            Palette::current(cx).focus,
        )
        .size_full()
        .overflow_y_scroll()
        .track_scroll(&scroll)
        .child(self.content)
        .vertical_scrollbar(&scroll)
    }
}

pub(super) fn region(
    id: SharedString,
    label: &'static str,
    scroll: &ScrollHandle,
    handle: &gpui_kit::FocusHandle,
    focus: Hsla,
) -> gpui_kit::base::ObservedElement<Stateful<Div>> {
    let scroll = scroll.clone();
    div()
        .id(id)
        .test_support()
        .role(gpui_kit::Role::Region)
        .aria_label(label)
        .track_focus(handle)
        .border_1()
        .border_color(transparent_black())
        .focus_visible(move |style| style.border_color(focus))
        .on_key_down(move |event: &KeyDownEvent, window, cx| {
            if event.keystroke.modifiers != Default::default() {
                return;
            }
            let mut offset = scroll.offset();
            let page = scroll.bounds().size.height * 0.9;
            let step = window.rem_size() * 1.5;
            match event.keystroke.key.as_str() {
                "pageup" => offset.y += page,
                "pagedown" => offset.y -= page,
                "up" => offset.y += step,
                "down" => offset.y -= step,
                "left" => offset.x += step,
                "right" => offset.x -= step,
                "home" => offset.y = Default::default(),
                "end" => offset.y = -scroll.max_offset().y,
                _ => return,
            }
            scroll.set_offset(offset);
            cx.stop_propagation();
            window.refresh();
        })
}
