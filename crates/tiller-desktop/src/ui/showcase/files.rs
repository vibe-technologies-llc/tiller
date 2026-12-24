use gpui::{IntoElement as _, ParentElement as _, Styled as _, div, px};
use tiller_client::{FileCell, FileColumn, FileKind, FilePath, FileRow, Tone, Uploads};

use crate::{
    clock::since_the_epoch,
    ui::{
        pages::{file_line, picture_of, transfer_line},
        parts::card::Card,
        skin::Skin,
    },
};

pub fn files(skin: Skin) -> Card {
    let rows = [
        ("Brackets", FileKind::Folder, false, None),
        (
            "benchy.gcode",
            FileKind::Gcode,
            true,
            Some(("Finished", Tone::Good)),
        ),
        (
            "printer.cfg",
            FileKind::Other,
            false,
            Some(("Failed", Tone::Danger)),
        ),
    ];
    let lines = [false, true].into_iter().flat_map(|is_narrow| {
        rows.map(|(name, kind, is_being_printed, outcome)| {
            let row = row(name, kind, is_being_printed, outcome);

            div()
                .h(px(64.0))
                .flex()
                .child(file_line(&row, picture_of(kind, skin), is_narrow, skin))
                .into_any_element()
        })
    });
    let transfers = transfers()
        .shown(since_the_epoch())
        .into_iter()
        .enumerate()
        .map(|(place, upload)| transfer_line(place, &upload.transfer, |_| {}, skin));

    Card::new("Files").children(lines).children(transfers)
}

fn row(
    name: &str,
    kind: FileKind,
    is_being_printed: bool,
    outcome: Option<(&'static str, Tone)>,
) -> FileRow {
    let cell = |column, text: &str, outcome| FileCell {
        column,
        text: text.to_owned(),
        outcome,
    };

    FileRow {
        path: FilePath::default().join(name).unwrap_or_default(),
        name: name.to_owned(),
        folder: "parts".to_owned(),
        kind,
        picture: None,
        cells: vec![
            cell(FileColumn::Size, "2.4 MB", None),
            cell(FileColumn::LastPrinted, "Yesterday 18:04", outcome),
        ],
        in_short: "2.4 MB · Yesterday 18:04".to_owned(),
        is_being_printed,
        in_words: name.to_owned(),
    }
}

fn transfers() -> Uploads {
    let mut uploads = Uploads::default();
    let folder = FilePath::default();

    uploads.add(&folder, "bracket.gcode", 14_300_000);

    let done = uploads.add(&folder, "benchy.gcode", 2_400_000);
    let refused = uploads.add(
        &folder,
        "a-name-longer-than-there-is-room-for-in-one-line.gcode",
        9,
    );

    uploads.end(done, Ok(()));
    uploads.end(
        refused,
        Err("File is loaded, upload not permitted".to_owned()),
    );
    uploads
}
