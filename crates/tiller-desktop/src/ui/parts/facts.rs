use gpui::{IntoElement, Rgba, Role, SharedString, div, prelude::*, px};
use tiller_client::Fact;

use crate::ui::{fonts::EvenFigures as _, skin::Skin};

pub fn facts(
    about: &'static str,
    facts: &[Fact],
    columns: Option<u16>,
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
                .when(columns.is_none(), Styled::whitespace_nowrap)
                .child(
                    div()
                        .text_size(px(12.0))
                        .line_height(px(18.0))
                        .text_color(skin.muted)
                        .child(*label),
                )
                .child(
                    div()
                        .even_figures()
                        .whitespace_nowrap()
                        .text_size(px(14.0))
                        .text_color(ink)
                        .child(value.clone()),
                )
        })
        .collect();

    div()
        .id("facts")
        .role(Role::List)
        .aria_label(about)
        .gap(px(12.0))
        .map(|list| match columns {
            Some(columns) => list.grid().grid_cols(columns),
            None => list.flex().gap_x(px(40.0)),
        })
        .children(facts)
}
