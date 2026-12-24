use serde_json::json;
use tiller_client::{Colouring, LegendKey, ShownViewer, Viewer, ViewerScene};

use super::{AREA, Bench, INKS, at_rest, just_after, printing};

fn scene(viewer: &Viewer) -> ViewerScene {
    viewer.scene(INKS, AREA, 1.0).unwrap()
}

fn shown(bench: &Bench, viewer: &Viewer) -> ShownViewer {
    ShownViewer::of(&bench.session, viewer).unwrap()
}

#[test]
fn it_follows_the_print_by_its_place_in_the_file() {
    let mut bench = Bench::live(printing("two.gcode", just_after("G1 X110 Y10 E5 F1200")));

    let mut viewer = bench.opened();

    let first = shown(&bench, &viewer);

    assert_eq!(first.layer, "Layer 1 of 2, 0.20 mm up");
    assert!(first.printed.unwrap().ends_with("% of this layer printed"));
    assert!(first.can_follow && first.follows);

    bench.report(&json!({"virtual_sdcard": {"file_position": just_after("G1 X90 Y60 E5 F4800")}}));

    assert!(viewer.hear(&bench.session));

    let second = shown(&bench, &viewer);

    assert_eq!(second.layer, "Layer 2 of 2, 0.40 mm up");
    assert_eq!(
        second.printed.as_deref(),
        Some("100 % of this layer printed")
    );
}

#[test]
fn a_reading_that_changes_nothing_shown_redraws_nothing() {
    let after_a_wall = just_after("G1 X110 Y10 E5 F1200");
    let mut bench = Bench::live(printing("two.gcode", after_a_wall));

    let mut viewer = bench.opened();

    let before = scene(&viewer);

    bench.report(&json!({
        "virtual_sdcard": {"file_position": after_a_wall + 9},
        "toolhead": {"position": [1.0, 2.0, 3.0, 4.0]}
    }));

    assert!(!viewer.hear(&bench.session));
    assert_eq!(scene(&viewer), before);

    bench.report(&json!({"virtual_sdcard": {"file_position": just_after("G1 X110 Y110 E5")}}));

    assert!(viewer.hear(&bench.session));
    assert_ne!(scene(&viewer), before);
}

#[test]
fn a_layer_chosen_by_hand_stays_until_somebody_follows_again() {
    let mut bench = Bench::live(printing("two.gcode", just_after("G1 X110 Y10 E5 F1200")));

    let mut viewer = bench.opened();

    viewer.climb(1);

    let ahead = shown(&bench, &viewer);

    assert_eq!(ahead.printed.as_deref(), Some("Still to come"));
    assert!(ahead.can_follow && !ahead.follows);

    bench.report(&json!({"virtual_sdcard": {"file_position": just_after("G1 X90 Y60 E5 F4800")}}));
    viewer.hear(&bench.session);
    viewer.descend(1);

    assert_eq!(shown(&bench, &viewer).printed.as_deref(), Some("Printed"));

    viewer.follow(true);

    assert_eq!(viewer.layer(), 1);
    assert!(shown(&bench, &viewer).follows);
}

#[test]
fn another_file_on_the_printer_is_offered_and_not_followed() {
    let bench = Bench::live(printing("another.gcode", 100));

    let viewer = bench.opened();
    let shown = shown(&bench, &viewer);

    assert_eq!(shown.printed, None);
    assert!(!shown.can_follow);
    assert_eq!(
        shown.offers[0].label,
        "View another.gcode, which is on the printer"
    );
}

#[test]
fn a_file_changed_since_is_not_followed_by_places_it_does_not_have() {
    let mut bench = Bench::live(printing("two.gcode", just_after("G1 X110 Y10 E5 F1200")));

    let mut viewer = bench.opened();

    bench.is_changed_to(9_000);

    assert!(viewer.hear(&bench.session));
    assert!(!shown(&bench, &viewer).can_follow);
}

#[test]
fn without_a_print_the_whole_file_is_there_up_to_its_top() {
    let bench = Bench::live(at_rest());

    let mut viewer = bench.opened();

    assert_eq!((viewer.layer(), viewer.layers()), (1, 2));
    assert_eq!(shown(&bench, &viewer).printed, None);

    viewer.descend(Viewer::MANY_LAYERS);

    assert_eq!(viewer.layer(), 0);

    viewer.climb(Viewer::MANY_LAYERS);

    assert_eq!(viewer.layer(), 1);
}

#[test]
fn the_legend_says_in_words_what_a_colour_means_and_how_much_there_is_of_it() {
    let bench = Bench::live(at_rest());

    let mut viewer = bench.opened();

    let told = |viewer: &Viewer| -> Vec<(String, String, bool)> {
        shown(&bench, viewer)
            .legend
            .entries
            .into_iter()
            .map(|entry| (entry.name, entry.share, entry.is_shown))
            .collect()
    };
    let entry = |name: &str, share: &str, is_shown| (name.to_owned(), share.to_owned(), is_shown);

    assert_eq!(
        told(&viewer),
        [
            entry("Outer wall", "87 %", true),
            entry("Sparse infill", "13 %", true)
        ]
    );

    let infill = shown(&bench, &viewer).legend.entries[1].key;

    viewer.show_alone(infill);

    assert_eq!(
        told(&viewer),
        [
            entry("Outer wall", "87 %", false),
            entry("Sparse infill", "13 %", true)
        ]
    );
    assert!(!shown(&bench, &viewer).shows_all);

    viewer.colour_by(Colouring::Speed);

    assert_eq!(
        told(&viewer),
        [
            entry("20 to 30 mm/s", "87 %", true),
            entry("80 to 90 mm/s", "13 %", true)
        ]
    );

    viewer.colour_by(Colouring::Tool);

    assert_eq!(told(&viewer), [entry("T0", "100 %", true)]);
    assert_eq!(
        shown(&bench, &viewer).legend.entries[0].key,
        LegendKey::Tool(0)
    );
}

#[test]
fn a_screen_reader_is_told_the_layer_the_print_and_the_side_it_is_seen_from() {
    let bench = Bench::live(printing("two.gcode", just_after("G1 X10 Y10 E5")));

    let mut viewer = bench.opened();

    assert_eq!(
        shown(&bench, &viewer).in_words,
        "Layer 1 of 2, 0.20 mm up. 100 % of this layer printed. Seen from above"
    );

    viewer.look_from(tiller_client::ViewerCamera::on(
        tiller_client::ViewerFace::InSpace,
    ));

    assert!(
        shown(&bench, &viewer)
            .in_words
            .ends_with("Seen from the front left, 35° up")
    );
}
