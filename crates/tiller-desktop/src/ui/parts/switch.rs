use gpui::{
    App, Context, ElementId, IntoElement, Render, RenderOnce, Role, SharedString, Toggled, Window,
    div, prelude::*, px,
};

use crate::{
    connection::Answer,
    ui::{
        parts::{
            grip::{Grip, Gripped},
            reach::Reach,
            sight::KeepsInSight as _,
            tooltip::Tooltip,
        },
        skin::Skin,
    },
};

type OnTurn = Box<dyn Fn(bool, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Switch {
    id: ElementId,
    label: SharedString,
    is_named_beside: bool,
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
            is_named_beside: false,
            is_on,
            refused: None,
            on_turn: Box::new(on_turn),
        }
    }

    pub fn named_beside(self) -> Self {
        Self {
            is_named_beside: true,
            ..self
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
        let mut reach = Reach::of(&self.id, None, self.refused.as_ref(), window, cx);

        let (rim, fill, knob) = match (is_refused, is_on) {
            (true, _) => (skin.border, skin.clear(), skin.muted),
            (false, true) => (skin.accent, skin.accent, skin.accent_ink),
            (false, false) => (skin.muted, skin.clear(), skin.muted),
        };
        let name = self.label.to_string();

        div()
            .id(self.id)
            .debug_selector(|| name)
            .keeps_in_sight(&reach.focus)
            .role(Role::Switch)
            .aria_label(self.label.clone())
            .aria_toggled(if is_on { Toggled::True } else { Toggled::False })
            .relative()
            .flex()
            .items_center()
            .gap(px(12.0))
            .min_h(px(36.0))
            .rounded(px(10.0))
            .text_color(if is_refused { skin.muted } else { skin.text })
            .focus_visible(|switch| skin.ring(switch))
            .when(!self.is_named_beside, |switch| {
                switch.child(div().flex_1().min_w_0().child(self.label))
            })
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
            .children(reach.told.take())
            .map(|switch| match self.refused {
                Some(reason) => {
                    let switch = switch.tooltip(Tooltip::build(reason.clone(), None));

                    reach.explain(switch, reason)
                }

                None => switch
                    .cursor_pointer()
                    .on_click(move |_, window, cx| (self.on_turn)(!is_on, window, cx)),
            })
    }
}

pub struct HeldSwitch {
    label: SharedString,
    is_named_beside: bool,
    is_on: bool,
    refused: Option<SharedString>,
    grip: Grip,
}

impl Gripped for HeldSwitch {
    fn grip(&mut self) -> &mut Grip {
        &mut self.grip
    }
}

impl HeldSwitch {
    pub fn new(
        label: impl Into<SharedString>,
        is_on: bool,
        on_turn: impl Fn(bool, &mut Window, &mut App) -> Option<Answer> + 'static,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            label: label.into(),
            is_named_beside: false,
            is_on,
            refused: None,
            grip: Grip::new(
                move |value, window, cx| on_turn(value > 0.0, window, cx),
                cx,
            ),
        }
    }

    pub fn named_beside(self) -> Self {
        Self {
            is_named_beside: true,
            ..self
        }
    }

    pub fn rename(&mut self, label: impl Into<SharedString>, cx: &mut Context<Self>) {
        let label = label.into();

        if self.label != label {
            self.label = label;
            cx.notify();
        }
    }

    pub fn report(&mut self, is_on: bool, cx: &mut Context<Self>) {
        if self.is_on != is_on {
            self.is_on = is_on;
            cx.notify();
        }
    }

    pub fn refuse(&mut self, reason: Option<SharedString>, cx: &mut Context<Self>) {
        if self.refused != reason {
            self.refused = reason;
            cx.notify();
        }
    }

    pub fn is_on(&self) -> bool {
        self.grip.shown(as_a_value(self.is_on)) > 0.0
    }
}

impl Render for HeldSwitch {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let held = cx.entity();
        let turn = move |is_on, window: &mut Window, cx: &mut App| {
            held.update(cx, |held, cx| {
                held.grip.send(as_a_value(is_on), window, cx);
            });
        };

        Switch::new("switch", self.label.clone(), self.is_on(), turn)
            .when(self.is_named_beside, Switch::named_beside)
            .refused(self.refused.clone())
    }
}

fn as_a_value(is_on: bool) -> f64 {
    f64::from(u8::from(is_on))
}
