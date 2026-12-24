use gpui::{Entity, div, prelude::*, px};

use crate::ui::parts::{card::Card, changed_lines::ChangedLines, tick::Tick};

pub fn setup(lines: Entity<ChangedLines>) -> Card {
    let ticks = [
        Tick::new(
            "ticked",
            "Add [pause_resume] to printer.cfg.",
            true,
            |_, _, _| {},
        ),
        Tick::new("noted", "Replace tiller-purge.cfg.", false, |_, _, _| {})
            .note(Some("You are asked once more before this is done.")),
        Tick::new(
            "refused",
            "Add [display_status] to printer.cfg.",
            false,
            |_, _, _| {},
        )
        .refused(Some("Not possible: printer.cfg cannot be written.")),
    ];

    Card::new("Setting something up")
        .child(div().flex().flex_col().gap(px(4.0)).children(ticks))
        .child(lines)
}
