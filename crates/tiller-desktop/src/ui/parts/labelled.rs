use gpui::{
    AnyElement, App, Entity, Focusable as _, IntoElement, RenderOnce, SharedString, Window, div,
    prelude::*, px,
};

use crate::ui::{parts::text_field::TextField, skin::Skin};

#[derive(IntoElement)]
pub struct Labelled {
    label: SharedString,
    field: Entity<TextField>,
    problem: Option<SharedString>,
    help: Option<SharedString>,
}

impl Labelled {
    pub fn new(label: impl Into<SharedString>, field: &Entity<TextField>) -> Self {
        Self {
            label: label.into(),
            field: field.clone(),
            problem: None,
            help: None,
        }
    }

    pub fn problem(self, problem: Option<impl Into<SharedString>>) -> Self {
        Self {
            problem: problem.map(Into::into),
            ..self
        }
    }

    pub fn help(self, words: impl Into<SharedString>) -> Self {
        Self {
            help: Some(words.into()),
            ..self
        }
    }
}

impl RenderOnce for Labelled {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let skin = Skin::of(cx);
        let is_focused = self.field.focus_handle(cx).is_focused(window);

        let rim = if self.problem.is_some() {
            skin.warning
        } else if is_focused {
            skin.accent
        } else {
            skin.border
        };
        let small = || div().text_size(px(13.0)).line_height(px(19.0));

        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(small().text_color(skin.muted).child(self.label))
            .child(
                div()
                    .flex()
                    .items_center()
                    .h(px(38.0))
                    .px(px(12.0))
                    .rounded(px(10.0))
                    .border_1()
                    .border_color(rim)
                    .bg(skin.ground)
                    .child(self.field),
            )
            .children(
                self.problem
                    .map(|words| small().text_color(skin.warning).child(words)),
            )
            .children(
                self.help
                    .map(|words| small().text_color(skin.muted).child(words)),
            )
    }
}

pub fn named_above(
    label: impl Into<SharedString>,
    control: impl IntoElement,
    skin: Skin,
) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(
            div()
                .text_size(px(13.0))
                .text_color(skin.muted)
                .child(label.into()),
        )
        .child(control)
        .into_any_element()
}
