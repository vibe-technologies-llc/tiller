use gpui::{Context, IntoElement, Pixels, Render, Window, div, prelude::*, px};
use tiller_client::{Download, FileCell, FileColumn, FileKind, FilePath, FileRow, Tone, Uploads};

use crate::{
    clock::since_the_epoch,
    ui::{
        pages::{columns_that_fit, file_line, picture_of, transfer_line},
        parts::{card::Card, room::follow_the_width},
        skin::Skin,
    },
};

const RESERVED_FOR_NAME: f32 = 180.0;

#[derive(Default)]
pub struct ShownFiles {
    width: Option<Pixels>,
}

impl ShownFiles {
    pub fn card(files: &gpui::Entity<Self>) -> Card {
        Card::new("Files").child(files.clone())
    }

    fn fit_into(&mut self, width: Pixels, cx: &mut Context<Self>) {
        if self.width != Some(width) {
            self.width = Some(width);
            cx.notify();
        }
    }
}

impl Render for ShownFiles {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let columns = self
            .width
            .map(|width| columns_that_fit(width, RESERVED_FOR_NAME));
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
                let mut row = row(name, kind, is_being_printed, outcome);

                if !is_narrow && let Some(count) = columns {
                    row.cells.truncate(count);
                }

                div()
                    .h(px(64.0))
                    .flex()
                    .child(file_line(&row, picture_of(kind, skin), is_narrow, skin))
                    .into_any_element()
            })
        });
        let now = since_the_epoch();
        let uploads = transfers().shown(now);
        let before = uploads.len();
        let transfers = uploads
            .into_iter()
            .enumerate()
            .map(|(place, upload)| transfer_line(place, &upload.transfer, |_| {}, skin));
        let mut archive = Download::of_unknown_size("collection-20261228.zip", now);

        archive.has_moved(1_840_000);

        let archive_line = transfer_line(before, &archive.shown(now), |_| {}, skin);

        div()
            .relative()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(follow_the_width(Self::fit_into, cx))
            .children(lines)
            .children(transfers)
            .child(archive_line)
    }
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

#[cfg(test)]
mod tests {
    use gpui::{
        Context, Entity, IntoElement, Pixels, Render, TestAppContext, Window, div, prelude::*, px,
    };

    use super::ShownFiles;
    use crate::ui::prepare;

    const PHONE_CARD: f32 = 358.0;
    const WIDE_CARD: f32 = 520.0;
    const LEAST_NAME_WIDTH: f32 = 120.0;

    struct Framed {
        width: Pixels,
        files: Entity<ShownFiles>,
    }

    impl Render for Framed {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(self.width).child(ShownFiles::card(&self.files))
        }
    }

    #[gpui::test]
    fn a_file_row_keeps_room_for_the_name_at_phone_width(cx: &mut TestAppContext) {
        cx.update(prepare);

        let (_, mut window) = cx.add_window_view(|_, cx| Framed {
            width: px(PHONE_CARD),
            files: cx.new(|_| ShownFiles::default()),
        });

        window.run_until_parked_with_frame();
        window.run_until_parked_with_frame();

        for name in ["Brackets", "benchy.gcode", "printer.cfg"] {
            let selector = format!("wide file name {name}");
            let bounds = window
                .update(|window, _| window.debug_bounds(&selector))
                .unwrap();

            assert!(
                bounds.size.width >= px(LEAST_NAME_WIDTH),
                "{name} got only {:?} at {PHONE_CARD} px",
                bounds.size.width
            );
        }

        let (_, mut wide) = cx.add_window_view(|_, cx| Framed {
            width: px(WIDE_CARD),
            files: cx.new(|_| ShownFiles::default()),
        });

        wide.run_until_parked_with_frame();
        wide.run_until_parked_with_frame();

        let wide_bounds = wide
            .update(|window, _| window.debug_bounds("wide file name benchy.gcode"))
            .unwrap();

        assert!(
            wide_bounds.size.width >= px(LEAST_NAME_WIDTH),
            "benchy.gcode got only {:?} at {WIDE_CARD} px",
            wide_bounds.size.width
        );
    }
}
