use gpui::{Div, FontWeight, Role, Stateful, div, prelude::*, px};
use tiller_client::Completion;

use crate::ui::{fonts::MONO, skin::Skin};

pub const ROW: f32 = 36.0;
const ROOM_FOR_THE_NAME: f32 = 260.0;

pub fn suggestion(
    index: usize,
    completion: &Completion,
    is_reached: bool,
    skin: Skin,
) -> Stateful<Div> {
    let [before, found, after] = completion.around_the_found().map(str::to_owned);
    let selector = format!("suggestion {}", completion.name);

    div()
        .id(index)
        .debug_selector(|| selector)
        .role(Role::ListBoxOption)
        .aria_label(format!("{}. {}", completion.name, completion.words))
        .aria_selected(is_reached)
        .flex()
        .flex_none()
        .items_center()
        .gap(px(16.0))
        .w_full()
        .h(px(ROW))
        .px(px(12.0))
        .rounded(px(5.0))
        .border_1()
        .border_color(if is_reached { skin.accent } else { skin.raised })
        .when(is_reached, |row| row.bg(skin.hover))
        .cursor_pointer()
        .hover(|row| row.bg(skin.hover))
        .child(
            div()
                .flex()
                .flex_none()
                .w(px(ROOM_FOR_THE_NAME))
                .overflow_hidden()
                .font_family(MONO)
                .text_size(px(13.0))
                .child(before)
                .child(
                    div()
                        .font_weight(FontWeight::BOLD)
                        .text_color(skin.accent)
                        .child(found),
                )
                .child(after),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(13.0))
                .text_color(skin.muted)
                .child(completion.words.clone()),
        )
}
