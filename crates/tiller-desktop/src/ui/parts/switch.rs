use gpui::{
    App, ElementId, IntoElement, RenderOnce, Role, SharedString, Toggled, Window, div, prelude::*,
    px,
};

use crate::ui::{
    parts::tooltip::{Tooltip, reason_below},
    skin::Skin,
};

type OnTurn = Box<dyn Fn(bool, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Switch {
    id: ElementId,
    label: SharedString,
    is_on: bool,
    refused: Option<SharedString>,
    on_turn: OnTurn,
}

impl Switch {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        is_on: bool,
        on_turn: impl Fn(bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            is_on,
            refused: None,
            on_turn: Box::new(on_turn),
        }
    }

    pub fn refused(self, reason: Option<impl Into<SharedString>>) -> Self {
        Self {
            refused: reason.map(Into::into),
            ..self
        }
    }
}

impl RenderOnce for Switch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let skin = Skin::of(cx);
        let is_on = self.is_on;
        let is_refused = self.refused.is_some();
        let focus = window
            .use_keyed_state(self.id.clone(), cx, |_, cx| cx.focus_handle().tab_stop(true))
            .read(cx)
            .clone();

        let is_reached_by_keyboard = focus.is_focused(window) && window.last_input_was_keyboard();
        let told_by_focus = self
            .refused
            .clone()
            .filter(|_| is_reached_by_keyboard)
            .map(|reason| reason_below(reason, skin));

        let (rim, fill, knob) = match (is_refused, is_on) {
            (true, _) => (skin.border, skin.clear(), skin.muted),
            (false, true) => (skin.accent, skin.accent, skin.accent_ink),
            (false, false) => (skin.muted, skin.clear(), skin.muted),
        };
        let name = self.label.to_string();

        div()
            .id(self.id)
            .debug_selector(|| name)
            .track_focus(&focus)
            .role(Role::Switch)
            .aria_label(self.label.clone())
            .aria_toggled(if is_on { Toggled::True } else { Toggled::False })
            .relative()
            .flex()
            .items_center()
            .gap(px(12.0))
            .min_h(px(36.0))
            .rounded(px(6.0))
            .text_color(if is_refused { skin.muted } else { skin.text })
            .focus_visible(|switch| skin.ring(switch))
            .child(div().flex_1().min_w_0().child(self.label))
            .child(
                div()
                    .text_size(px(13.0))
                    .text_color(skin.muted)
                    .child(if is_on { "on" } else { "off" }),
            )
            .child(
                div()
                    .relative()
                    .w(px(40.0))
                    .h(px(22.0))
                    .rounded(px(11.0))
                    .border_1()
                    .border_color(rim)
                    .bg(fill)
                    .child(
                        div()
                            .absolute()
                            .top(px(3.0))
                            .left(px(if is_on { 21.0 } else { 3.0 }))
                            .size(px(14.0))
                            .rounded_full()
                            .bg(knob),
                    ),
            )
            .children(told_by_focus)
            .map(|switch| match self.refused {
                Some(reason) => switch
                    .aria_disabled(true)
                    .aria_description(reason.clone())
                    .tooltip(Tooltip::build(reason, None)),

                None => switch
                    .cursor_pointer()
                    .on_click(move |_, window, cx| (self.on_turn)(!is_on, window, cx)),
            })
    }
}
