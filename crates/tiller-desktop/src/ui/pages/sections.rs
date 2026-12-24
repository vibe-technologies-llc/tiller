use gpui::{Div, IntoElement, Role, SharedString, Window, div, prelude::*, px};
use tiller_client::Section;

use crate::ui::{fonts::EvenFigures as _, parts::card::Card, skin::Skin};

const TWO_COLUMNS_FROM: f32 = 1000.0;
const GAP: f32 = 20.0;

pub fn facts(section: &Section, skin: Skin) -> impl IntoElement + use<> {
    let facts: Vec<_> = section
        .facts
        .iter()
        .map(|(label, value)| {
            let spoken = format!("{label}: {value}");
            let selector = spoken.clone();

            div()
                .id(SharedString::from(label.clone()))
                .role(Role::ListItem)
                .debug_selector(|| selector)
                .aria_label(spoken)
                .flex()
                .gap(px(12.0))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_color(skin.muted)
                        .child(label.clone()),
                )
                .child(div().flex_1().min_w_0().even_figures().child(value.clone()))
        })
        .collect();

    div()
        .id("facts")
        .role(Role::List)
        .flex()
        .flex_col()
        .gap(px(8.0))
        .children(facts)
}

pub fn sections(sections: &[Section], window: &Window, skin: Skin) -> Div {
    let is_wide = window.viewport_size().width >= px(TWO_COLUMNS_FROM);
    let half = sections.len().div_ceil(2);

    let columns = if is_wide {
        sections.chunks(half.max(1)).collect()
    } else {
        vec![sections]
    };

    div()
        .flex()
        .items_start()
        .gap(px(GAP))
        .children(columns.into_iter().map(|column| {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(px(GAP))
                .children(
                    column
                        .iter()
                        .map(|section| Card::new(section.title).child(facts(section, skin))),
                )
        }))
}
