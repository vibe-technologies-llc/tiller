use gpui::{
    AnyElement, App, Div, ElementId, Entity, FocusHandle, SharedString, Stateful, Window,
    prelude::*,
};

use crate::ui::{parts::tooltip::reason_below, skin::Skin};

pub struct Reach {
    pub focus: FocusHandle,
    pub told: Option<AnyElement>,
    pressed: Entity<Pressed>,
}

struct Pressed {
    focus: FocusHandle,
    while_refused: bool,
}

impl Reach {
    pub fn of(
        id: &ElementId,
        focus: Option<&FocusHandle>,
        refused: Option<&SharedString>,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let pressed = window.use_keyed_state(id.clone(), cx, |_, cx| Pressed {
            focus: cx.focus_handle().tab_stop(true),
            while_refused: false,
        });
        let focus = focus.unwrap_or(&pressed.read(cx).focus).clone();
        let is_focused = focus.is_focused(window);

        if !is_focused || refused.is_none() {
            pressed.update(cx, |pressed, _| pressed.while_refused = false);
        }

        let is_asked =
            is_focused && (window.last_input_was_keyboard() || pressed.read(cx).while_refused);
        let told = refused
            .filter(|_| is_asked)
            .map(|reason| reason_below(reason.clone(), Skin::of(cx)));

        Self {
            focus,
            told,
            pressed,
        }
    }

    pub fn explain(&self, control: Stateful<Div>, reason: SharedString) -> Stateful<Div> {
        let pressed = self.pressed.clone();

        control
            .aria_disabled(true)
            .aria_description(reason)
            .on_click(move |_, _, cx| {
                pressed.update(cx, |pressed, cx| {
                    pressed.while_refused = true;
                    cx.notify();
                });
            })
    }
}
