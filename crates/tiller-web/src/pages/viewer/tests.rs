use std::{
    pin::pin,
    task::{Context, Poll, Waker},
};

use serde_json::{Value, json};
use tiller_client::{PaintedArea, ViewerError, ViewerInks, ViewerRoom};

use super::{canvas::follow_the_scene, *};
use crate::{
    bench::Bench,
    browser::{CallOff, Stream},
};

const GCODE: &str = "\
M83
;LAYER_CHANGE
G1 X10 Y10 Z0.2 F6000
;TYPE:Outer wall
G1 X110 Y10 E5 F1200
G1 X110 Y110 E5
;LAYER_CHANGE
G1 X30 Y60 Z0.4 F6000
;TYPE:Sparse infill
G1 X90 Y60 E5 F4800
";

fn printer(file: &str, position: usize) -> Value {
    json!({
        "print_stats": {"filename": file, "state": "printing"},
        "virtual_sdcard": {"file_position": position, "progress": 0.1, "is_active": true},
        "toolhead": {"homed_axes": "xyz", "extruder": "extruder"},
        "heater_bed": {"temperature": 60.0, "target": 60.0}
    })
}

fn file() -> FilePath {
    FilePath::of_a_gcode("a.gcode").unwrap()
}

fn after(words: &str) -> usize {
    GCODE.find(words).unwrap() + words.len() + 1
}

fn at_once<T>(future: impl Future<Output = T>) -> T {
    match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(outcome) => outcome,
        Poll::Pending => panic!("nothing it waits for ever comes"),
    }
}

fn seen(bench: &Bench) -> (ViewerDesk, Seen) {
    let desk = ViewerDesk::new(bench.link);

    (
        desk,
        Seen {
            link: bench.link,
            viewer: desk.viewer(),
        },
    )
}

fn opened(bench: &Bench) -> Seen {
    let (desk, seen) = seen(bench);
    let wanted = std::cell::Cell::new(true);

    bench.link.read(|session| {
        seen.viewer.update(|viewer| {
            viewer.load(session, &file(), since_the_epoch());
        });
    });
    Stream::serves(Ok(vec![Ok(&GCODE[..40]), Ok(&GCODE[40..])]));

    let read = at_once(desk.read("/a.gcode", &CallOff::new(), &wanted)).unwrap();

    seen.change(|viewer| assert!(viewer.is_loading()));
    bench.link.read(|session| {
        seen.viewer
            .update(|viewer| viewer.open(session, read.into()));
    });
    seen
}

fn count<T: Clone + PartialEq + Send + Sync + 'static>(memo: Memo<T>) -> Memo<u32> {
    memo.with_untracked(|_| ());

    Memo::new(move |runs: Option<&u32>| {
        memo.with(|_| ());
        runs.map_or(0, |runs| runs + 1)
    })
}

fn scene(seen: Seen) -> Memo<Option<tiller_client::ViewerScene>> {
    let hue = tiller_client::Hue(0);
    let inks = Memo::new(move |_| ViewerInks::on(hue, hue, hue, hue));
    let area = Memo::new(|_| PaintedArea {
        width: 300.0,
        height: 200.0,
    });

    follow_the_scene(seen, inks, area, 1.0)
}

#[test]
fn a_reading_that_changes_nothing_shown_draws_nothing_again() {
    let bench = Bench::with(printer("a.gcode", after("G1 X110 Y10 E5 F1200")));

    let seen = opened(&bench);
    let picture = count(scene(seen));
    let words = count(follow_the_shown(seen));
    let blank = count(follow_the_blank(seen));

    let counts = || [picture, words, blank].map(|count| count.get_untracked());

    assert_eq!(counts(), [0, 0, 0]);

    bench.report(&json!({"heater_bed": {"temperature": 60.2}}));
    bench.report(&json!({
        "virtual_sdcard": {"file_position": after("G1 X110 Y10 E5 F1200") + 5}
    }));

    assert_eq!(counts(), [0, 0, 0]);

    bench.report(&json!({"virtual_sdcard": {"file_position": after("G1 X110 Y110 E5")}}));

    assert_eq!(counts(), [1, 1, 0]);
}

#[test]
fn the_print_is_followed_until_a_layer_is_chosen_by_hand() {
    let bench = Bench::with(printer("a.gcode", after("G1 X110 Y10 E5 F1200")));

    let seen = opened(&bench);
    let shown = follow_the_shown(seen);
    let told = move || {
        let shown = shown.get_untracked().unwrap();

        (shown.layer, shown.printed.unwrap(), shown.follows)
    };

    assert!(told().0.starts_with("Layer 1 of 2") && told().2);

    bench.report(&json!({"virtual_sdcard": {"file_position": after("G1 X90 Y60 E5 F4800")}}));

    assert!(told().0.starts_with("Layer 2 of 2") && told().2);

    seen.change(|viewer| viewer.descend(1));

    assert!(told().0.starts_with("Layer 1 of 2"));
    assert_eq!((told().1.as_str(), told().2), ("Printed", false));
}

#[test]
fn a_file_is_not_fetched_before_somebody_asks_and_offered_with_a_reason_when_it_cannot_be() {
    let bench = Bench::with(printer("a.gcode", 0));

    let (_, seen) = seen(&bench);
    let blank = follow_the_blank(seen);

    let offer = blank.get_untracked().unwrap().offer.unwrap();

    assert_eq!((offer.path, offer.refused), (file(), None));
    assert_eq!(Stream::asked(), Vec::<String>::new());

    bench.link.change(|session| {
        session.closed();
    });

    assert!(
        blank
            .get_untracked()
            .unwrap()
            .offer
            .is_none_or(|offer| offer.refused.is_some())
    );
}

#[test]
fn a_file_that_ends_in_the_middle_or_is_gone_opens_nothing_and_says_why() {
    let bench = Bench::with(printer("a.gcode", 0));

    let (desk, _) = seen(&bench);
    let wanted = std::cell::Cell::new(true);

    let read = || at_once(desk.read("/a.gcode", &CallOff::new(), &wanted)).map(|_| ());

    Stream::serves(Ok(vec![Ok(&GCODE[..40]), Err(ViewerError::Lost)]));

    assert_eq!(read(), Err(ViewerError::Lost));

    Stream::serves(Err(ViewerError::Gone));

    assert_eq!(read(), Err(ViewerError::Gone));
    assert_eq!(Stream::asked(), ["/a.gcode", "/a.gcode"]);
    assert_eq!(desk.viewer().read_untracked().room(), ViewerRoom::Browser);
}

#[test]
fn a_reading_called_off_ends_with_the_next_piece() {
    let bench = Bench::with(printer("a.gcode", 0));

    let (desk, _) = seen(&bench);
    let wanted = std::cell::Cell::new(false);

    Stream::serves(Ok(vec![Ok(GCODE), Ok(GCODE)]));

    assert!(at_once(desk.read("/a.gcode", &CallOff::new(), &wanted)).is_err());
    assert_eq!(desk.viewer().read_untracked().layers(), 0);
}
