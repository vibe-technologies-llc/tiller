use gpui::{
    App, Div, ElementId, IntoElement, RenderOnce, Role, SharedString, Toggled, Window, div,
    prelude::*, px,
};

use crate::ui::{
    parts::{
        icon::{Glyph, Icon},
        reach::Reach,
        sight::KeepsInSight as _,
    },
    skin::Skin,
};

pub const BOX: f32 = 16.0;

type OnTick = Box<dyn Fn(bool, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Tick {
    id: ElementId,
    label: SharedString,
    is_on: bool,
    note: Option<SharedString>,
    refused: Option<SharedString>,
    then: OnTick,
}

impl Tick {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        is_on: bool,
        on_tick: impl Fn(bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            is_on,
            note: None,
            refused: None,
            then: Box::new(on_tick),
        }
    }

    pub fn note(self, note: Option<impl Into<SharedString>>) -> Self {
        Self {
            note: note.map(Into::into),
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

impl RenderOnce for Tick {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let skin = Skin::of(cx);
        let reach = Reach::of(&self.id, None, None, window, cx);
        let is_on = self.is_on;
        let is_refused = self.refused.is_some();
        let more = self.refused.or(self.note);
        let name = self.label.to_string();

        div()
            .id(self.id)
            .debug_selector(|| name)
            .keeps_in_sight(&reach.focus)
            .role(Role::CheckBox)
            .aria_label(self.label.clone())
            .aria_toggled(if is_on { Toggled::True } else { Toggled::False })
            .aria_disabled(is_refused)
            .when_some(
                more.clone(),
                gpui::StatefulInteractiveElement::aria_description,
            )
            .flex()
            .gap(px(10.0))
            .py(px(6.0))
            .rounded(px(4.0))
            .focus_visible(|tick| skin.ring(tick))
            .when(is_refused, |tick| tick.text_color(skin.muted))
            .when(!is_refused, |tick| {
                tick.cursor_pointer()
                    .on_click(move |_, window, cx| (self.then)(!is_on, window, cx))
            })
            .child(div().pt(px(3.0)).child(tick_box(is_on, skin)))
            .child(div().flex_1().min_w_0().child(self.label).children(
                more.map(|more| div().text_size(px(13.0)).text_color(skin.muted).child(more)),
            ))
    }
}

pub fn tick_box(is_on: bool, skin: Skin) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(BOX))
        .rounded(px(4.0))
        .border_1()
        .map(|tick| {
            if is_on {
                tick.border_color(skin.accent).bg(skin.accent).child(
                    Glyph::new(Icon::Check)
                        .size(px(12.0))
                        .colour(skin.accent_ink),
                )
            } else {
                tick.border_color(skin.muted)
            }
        })
}
