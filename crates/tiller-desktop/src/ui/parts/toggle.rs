use gpui::{
    App, Div, ElementId, IntoElement, RenderOnce, Role, SharedString, Stateful, Toggled, Window,
    div, prelude::*, px,
};

use crate::ui::{
    parts::{
        icon::{Glyph, Icon},
        reach::Reach,
        sight::KeepsInSight as _,
    },
    skin::Skin,
};

type OnTurn = Box<dyn Fn(bool, &mut Window, &mut App)>;

pub fn explanation(words: &'static str, skin: Skin) -> Div {
    div()
        .debug_selector(|| words.to_owned())
        .text_size(px(13.0))
        .text_color(skin.muted)
        .child(words)
}

#[derive(IntoElement)]
pub struct Toggle {
    id: ElementId,
    label: SharedString,
    is_on: bool,
    about: Option<SharedString>,
    on_turn: OnTurn,
}

impl Toggle {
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
            about: None,
            on_turn: Box::new(on_turn),
        }
    }

    pub fn about(self, about: Option<impl Into<SharedString>>) -> Self {
        Self {
            about: about.map(Into::into),
            ..self
        }
    }
}

impl RenderOnce for Toggle {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let skin = Skin::of(cx);
        let reach = Reach::of(&self.id, None, None, window, cx);
        let is_on = self.is_on;
        let name = self.label.to_string();

        div()
            .id(self.id)
            .debug_selector(|| name)
            .keeps_in_sight(&reach.focus)
            .role(Role::Button)
            .aria_label(self.label.clone())
            .aria_toggled(if is_on { Toggled::True } else { Toggled::False })
            .when_some(self.about, Stateful::aria_description)
            .flex()
            .flex_none()
            .items_center()
            .gap(px(6.0))
            .h(px(32.0))
            .px(px(12.0))
            .rounded(px(6.0))
            .border_1()
            .text_size(px(13.0))
            .whitespace_nowrap()
            .cursor_pointer()
            .map(|toggle| {
                if is_on {
                    toggle
                        .bg(skin.raised)
                        .border_color(skin.accent)
                        .text_color(skin.accent)
                } else {
                    toggle.border_color(skin.border).text_color(skin.muted)
                }
            })
            .hover(|toggle| toggle.bg(skin.hover))
            .focus_visible(|toggle| skin.ring(toggle))
            .on_click(move |_, window, cx| (self.on_turn)(!is_on, window, cx))
            .children(is_on.then(|| Glyph::new(Icon::Check).size(px(16.0)).colour(skin.accent)))
            .child(self.label)
    }
}
