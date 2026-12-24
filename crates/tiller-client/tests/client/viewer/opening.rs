use std::sync::Arc;

use tiller_client::{
    DecodedFile, FilePath, Session, ShownViewer, Tone, Viewer, ViewerBlank, ViewerError, ViewerRoom,
};

use super::{Bench, NOW, TWO_LAYERS, at_rest, decoded, printing, two};

fn blank(session: &Session, viewer: &Viewer) -> Option<ViewerBlank> {
    ViewerBlank::of(session, viewer, NOW)
}

#[test]
fn nothing_is_loaded_before_somebody_asks_and_the_size_is_told() {
    let bench = Bench::live(at_rest());

    let mut viewer = Viewer::within(ViewerRoom::Computer);

    let without_a_file = blank(&bench.session, &viewer).unwrap();

    assert_eq!(without_a_file.title, "No file is open");
    assert_eq!(without_a_file.offer, None);

    assert!(viewer.name(Some(two())));
    assert!(!viewer.name(Some(two())));

    let offered = blank(&bench.session, &viewer).unwrap();
    let offer = offered.offer.unwrap();

    assert_eq!(offered.title, "two.gcode");
    assert_eq!(offer.label, format!("Load {} B", TWO_LAYERS.len()));
    assert_eq!((offer.path, offer.refused), (two(), None));
    assert!(!viewer.is_loading());
}

#[test]
fn a_file_is_offered_and_refused_while_the_printer_is_not_connected() {
    let bench = Bench::unopened(at_rest());

    let mut viewer = Viewer::within(ViewerRoom::Phone);

    viewer.name(Some(two()));

    let offered = blank(&bench.session, &viewer).unwrap();

    assert_eq!(offered.offer.unwrap().label, "Load it");
    assert!(
        offered
            .words
            .contains("A phone or tablet draws a large one simpler")
    );
    assert!(
        blank(&bench.session, &viewer)
            .unwrap()
            .offer
            .unwrap()
            .refused
            .is_some()
    );
}

#[test]
fn the_file_on_the_printer_is_offered_where_none_was_named() {
    let bench = Bench::live(printing("two.gcode", 0));

    let offered = blank(&bench.session, &Viewer::default()).unwrap();

    assert_eq!(offered.title, "two.gcode is on the printer");
    assert_eq!(offered.offer.unwrap().path, two());
}

#[test]
fn a_file_is_read_with_its_progress_and_can_be_called_off() {
    let bench = Bench::live(at_rest());

    let mut viewer = Viewer::default();

    viewer.load(&bench.session, &two(), NOW);
    viewer.is_as_large_as(1000);
    viewer.has_read(250);

    let reading = blank(&bench.session, &viewer).unwrap();
    let transfer = reading.transfer.unwrap();

    assert_eq!(reading.title, "Reading two.gcode");
    assert_eq!(transfer.words, "25 % of 1.0 kB");
    assert!(transfer.can_be_called_off);

    viewer.call_off();

    assert_eq!(blank(&bench.session, &viewer).unwrap().title, "two.gcode");
}

#[test]
fn what_arrives_after_it_was_called_off_opens_nothing() {
    let bench = Bench::live(at_rest());

    let mut viewer = Viewer::default();

    viewer.load(&bench.session, &two(), NOW);
    viewer.call_off();
    viewer.open(&bench.session, decoded());
    viewer.fail(&ViewerError::Lost);

    assert!(viewer.file().is_none());
    assert!(blank(&bench.session, &viewer).unwrap().transfer.is_none());
}

#[test]
fn a_file_that_could_not_be_read_says_why_and_can_be_tried_again() {
    let bench = Bench::live(at_rest());

    let mut viewer = Viewer::default();

    viewer.load(&bench.session, &two(), NOW);
    viewer.fail(&ViewerError::Gone);

    let failed = blank(&bench.session, &viewer).unwrap();

    assert_eq!(failed.title, "two.gcode was not read");
    assert_eq!(failed.words, "The file is not on the printer any more.");
    assert_eq!(failed.offer.unwrap().label, "Try again");
}

#[test]
fn a_file_without_a_print_says_so() {
    let bench = Bench::live(at_rest());

    let mut viewer = Viewer::default();

    viewer.load(&bench.session, &two(), NOW);
    viewer.open(
        &bench.session,
        Arc::new(DecodedFile::read_whole(b"G28\nM84\n", ViewerRoom::Phone)),
    );

    assert_eq!(
        blank(&bench.session, &viewer).unwrap().title,
        "Nothing to draw in two.gcode"
    );
    assert_eq!(ShownViewer::of(&bench.session, &viewer), None);
}

#[test]
fn another_file_named_after_it_is_offered_and_not_loaded() {
    let bench = Bench::live(at_rest());

    let mut viewer = bench.opened();

    assert!(blank(&bench.session, &viewer).is_none());

    viewer.name(FilePath::of_a_gcode("another.gcode"));

    assert_eq!(
        blank(&bench.session, &viewer).unwrap().title,
        "another.gcode"
    );
    assert_eq!(ShownViewer::of(&bench.session, &viewer), None);
    assert!(viewer.has(&two()));
}

#[test]
fn a_file_changed_on_the_printer_since_is_told_and_can_be_loaded_again() {
    let mut bench = Bench::live(at_rest());

    let viewer = bench.opened();

    assert_eq!(
        ShownViewer::of(&bench.session, &viewer).unwrap().notes,
        Vec::<String>::new()
    );

    bench.is_changed_to(9_000);

    let shown = ShownViewer::of(&bench.session, &viewer).unwrap();

    assert!(shown.notes[0].contains("has changed since"));
    assert_eq!(shown.offers[0].label, "Load it again");
}

#[test]
fn a_failure_is_not_told_as_a_download_that_ended() {
    let bench = Bench::live(at_rest());

    let mut viewer = Viewer::default();

    viewer.load(&bench.session, &two(), NOW);

    let transfer = blank(&bench.session, &viewer).unwrap().transfer.unwrap();

    assert_eq!(transfer.tone, Tone::Good);
    assert_eq!(transfer.fraction, Some(0.0));
}
