use leptos::prelude::*;
use serde_json::json;
use tiller_client::{Look, Page, ThemeChoice};
use tiller_theme::{Colour, GLACIER, SNOWFIELD, Theme, Wash};

use super::*;
use crate::bench::Bench;

const ORANGE: Colour = Colour::hex(0xff_8a00);

fn printing_a_file_with_a_picture() -> Bench {
    let mut bench = Bench::with(json!({
        "print_stats": {"filename": "", "state": "standby"}
    }));

    bench.answers(
        "server.files.metadata",
        json!({
            "filename": "benchy.gcode",
            "thumbnails": [
                {"width": 48, "height": 48, "size": 1000, "relative_path": ".thumbs/benchy.png"}
            ]
        }),
    );
    bench.report(&json!({"print_stats": {"filename": "benchy.gcode", "state": "printing"}}));
    bench.answer_everything();
    bench
}

fn appearance_on_a_light_device(bench: &Bench) -> Appearance {
    let (is_dark_around, _) = signal(false);

    Appearance::over(bench.link, Look::default(), is_dark_around)
}

fn washed(theme: &Theme, tint: Colour) -> String {
    format!("--wash:{};", Wash::under_links(&theme.palette).of(tint))
}

#[test]
fn the_colour_of_the_printed_files_picture_washes_the_page_as_the_theme_in_use_reads_it() {
    let bench = printing_a_file_with_a_picture();
    let appearance = appearance_on_a_light_device(&bench);
    let colour = PrintColour::new();
    let route = Signal::stored(Route::Page(Page::Files));

    let wash = colour.follow(bench.link, appearance, route);

    colour.saw("benchy.gcode".to_owned(), Some(ORANGE));

    assert_eq!(wash.get_untracked(), washed(&GLACIER.theme(), ORANGE));

    appearance.choose(ThemeChoice::System);

    assert_eq!(wash.get_untracked(), washed(&SNOWFIELD.theme(), ORANGE));
}

#[test]
fn there_is_no_wash_without_a_colour_for_another_file_or_on_all_printers() {
    let bench = printing_a_file_with_a_picture();
    let appearance = appearance_on_a_light_device(&bench);
    let colour = PrintColour::new();
    let route = RwSignal::new(Route::Page(Page::Files));

    let wash = colour.follow(bench.link, appearance, route.into());

    assert_eq!(wash.get_untracked(), "");

    colour.saw("benchy.gcode".to_owned(), None);

    assert_eq!(wash.get_untracked(), "");

    colour.saw("bracket.gcode".to_owned(), Some(ORANGE));

    assert_eq!(wash.get_untracked(), "");

    colour.saw("benchy.gcode".to_owned(), Some(ORANGE));
    route.set(Route::Printers);

    assert_eq!(wash.get_untracked(), "");
}
