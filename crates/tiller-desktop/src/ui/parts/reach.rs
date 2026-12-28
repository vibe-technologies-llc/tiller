use gpui::{
    AnyElement, App, Div, ElementId, Entity, FocusHandle, MouseButton, SharedString, Stateful,
    Window, prelude::*,
};

use crate::ui::{parts::tooltip::reason_below, skin::Skin};

pub struct Reach {
    pub focus: FocusHandle,
    pub told: Option<AnyElement>,
    pub is_pointed_at: bool,
    pressed: Entity<Pressed>,
}

struct Pressed {
    focus: FocusHandle,
    while_refused: bool,
    is_pointed_at: bool,
    is_done_with: bool,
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
            is_pointed_at: false,
            is_done_with: false,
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

        let is_pointed_at = !window.last_input_was_keyboard()
            && pressed.read(cx).is_pointed_at
            && !pressed.read(cx).is_done_with;

        Self {
            focus,
            told,
            is_pointed_at,
            pressed,
        }
    }

    pub fn follow_the_pointer(&self, control: Stateful<Div>) -> Stateful<Div> {
        let pointed = self.pressed.clone();
        let done_with = self.pressed.clone();

        control
            .on_hover(move |is_over, _, cx| {
                pointed.update(cx, |pressed, cx| {
                    pressed.is_pointed_at = *is_over;
                    pressed.is_done_with &= *is_over;
                    cx.notify();
                });
            })
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                done_with.update(cx, |pressed, cx| {
                    pressed.is_done_with = true;
                    cx.notify();
                });
            })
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
