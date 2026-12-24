use gpui::{IntoElement, Rgba, Role, SharedString, div, prelude::*, px};
use tiller_client::Fact;

use crate::ui::{fonts::MONO, skin::Skin};

pub fn facts(
    about: &'static str,
    facts: &[Fact],
    columns: u16,
    ink: Rgba,
    skin: Skin,
) -> impl IntoElement + use<> {
    let facts: Vec<_> = facts
        .iter()
        .map(|Fact { label, value }| {
            let selector = format!("{label}: {value}");

            div()
                .id(SharedString::from(*label))
                .debug_selector(|| selector)
                .role(Role::ListItem)
                .aria_label(format!("{label}: {value}"))
                .flex()
                .flex_col()
                .min_w_0()
                .child(
                    div()
                        .text_size(px(12.0))
                        .line_height(px(18.0))
                        .text_color(skin.muted)
                        .child(*label),
                )
                .child(
                    div()
                        .font_family(MONO)
                        .text_size(px(13.0))
                        .text_color(ink)
                        .child(value.clone()),
                )
        })
        .collect();

    div()
        .id("facts")
        .role(Role::List)
        .aria_label(about)
        .grid()
        .grid_cols(columns)
        .gap(px(12.0))
        .children(facts)
}
