use gpui::{AnyElement, Div, FontWeight, IntoElement, Pixels, div, prelude::*, px};
use tiller_client::{FileCell, FileColumn, FileKind, FileRow, Icon, Tone};

use crate::ui::{fonts::EvenFigures as _, parts::icon::Glyph, skin::Skin};

pub const ROW: f32 = 64.0;
pub const NARROW_ROW: f32 = 72.0;
pub const GAP: f32 = 12.0;
pub const COLUMN: f32 = 108.0;
pub const PICTURE: f32 = 48.0;

const NARROW_PICTURE: f32 = 56.0;

pub fn columns_that_fit(width: Pixels, reserved: f32) -> usize {
    let room = (f32::from(width) - reserved) / (COLUMN + GAP);

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let count = room.max(0.0) as usize;

    count
}

pub fn file_line(
    row: &FileRow,
    picture: impl IntoElement,
    is_narrow: bool,
    skin: Skin,
) -> AnyElement {
    let side = if is_narrow { NARROW_PICTURE } else { PICTURE };
    let small = || {
        div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .w_full()
            .text_size(px(12.0))
            .line_height(px(17.0))
            .text_color(skin.muted)
    };

    let printed = row.is_being_printed.then(|| {
        small()
            .child(dot(Tone::Good, skin))
            .child(FileRow::BEING_PRINTED)
    });
    let folder = (!row.is_being_printed && !row.folder.is_empty())
        .then(|| small().child(div().truncate().child(row.folder.clone())));
    let in_short = (is_narrow && !row.is_being_printed).then(|| {
        small()
            .even_figures()
            .child(div().truncate().child(row.in_short.clone()))
    });
    let cells = row.cells.iter().map(|one| cell(one, skin));
    let layout = if is_narrow { "narrow" } else { "wide" };
    let name_selector = format!("{layout} file name {}", row.name);

    div()
        .flex()
        .flex_1()
        .items_center()
        .min_w_0()
        .h_full()
        .gap(px(GAP))
        .whitespace_nowrap()
        .child(div().flex_none().size(px(side)).child(picture))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .debug_selector(|| name_selector)
                        .w_full()
                        .truncate()
                        .font_weight(FontWeight::MEDIUM)
                        .child(row.name.clone()),
                )
                .children(printed)
                .children(folder)
                .children(in_short),
        )
        .when(!is_narrow, |line| line.children(cells))
        .into_any_element()
}

pub fn picture_of(kind: FileKind, skin: Skin) -> AnyElement {
    div()
        .flex()
        .items_center()
        .justify_center()
        .size_full()
        .rounded(px(10.0))
        .bg(skin.raised)
        .child(Glyph::new(icon_of(kind)).colour(skin.muted))
        .into_any_element()
}

pub fn heading(column: Option<FileColumn>) -> Div {
    let heading = div().flex().items_center().gap(px(4.0));

    match column {
        None => heading.flex_1().min_w_0(),
        Some(_) => heading.flex_none().w(px(COLUMN)).justify_end(),
    }
}

pub fn icon_of(kind: FileKind) -> Icon {
    match kind {
        FileKind::Folder => Icon::Files,
        FileKind::Gcode => Icon::Viewer,
        FileKind::Other => Icon::File,
    }
}

fn cell(cell: &FileCell, skin: Skin) -> Div {
    let outcome = cell.outcome.map(|(_, tone)| dot(tone, skin));

    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_end()
        .gap(px(6.0))
        .w(px(COLUMN))
        .even_figures()
        .text_size(px(13.0))
        .text_color(skin.muted)
        .children(outcome)
        .child(cell.text.clone())
}

fn dot(tone: Tone, skin: Skin) -> Div {
    div()
        .flex_none()
        .size(px(8.0))
        .rounded_full()
        .bg(skin.tone(tone))
}
