use gpui::{AnyElement, IntoElement, Role, div, prelude::*, px};
use tiller_client::{BedShape, MeshTable};

use crate::ui::{fonts::EvenFigures as _, skin::Skin};

const CELL: f32 = 68.0;
const ROW: f32 = 28.0;

pub fn numbers(shape: &BedShape, skin: Skin) -> AnyElement {
    let MeshTable { columns, rows } = MeshTable::of(shape);
    let line = || div().flex().flex_none().h(px(ROW)).items_center();
    let cell = |text: String| div().flex_none().w(px(CELL)).text_right().child(text);

    let head = line()
        .text_color(skin.muted)
        .child(cell(MeshTable::CORNER.to_owned()))
        .children(columns.into_iter().map(cell));
    let body = rows.into_iter().enumerate().map(|(index, row)| {
        let spoken = format!("y {}: {}", row.name, row.heights.join(", "));

        line()
            .id(index)
            .role(Role::Row)
            .aria_label(spoken)
            .child(cell(row.name).text_color(skin.muted))
            .children(row.heights.into_iter().map(cell))
    });

    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(div().text_color(skin.muted).child(MeshTable::ABOUT))
        .child(
            div()
                .id("bed-numbers")
                .debug_selector(|| "bed-numbers".to_owned())
                .role(Role::Table)
                .aria_label("Heights of the bed")
                .w_full()
                .overflow_x_scroll()
                .even_figures()
                .text_size(px(13.0))
                .child(head)
                .children(body),
        )
        .into_any_element()
}
