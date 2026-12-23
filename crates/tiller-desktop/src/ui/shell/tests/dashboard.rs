use gpui::{Entity, TestAppContext};
use serde_json::json;

use super::{Bench, server::Server};
use crate::ui::pages::{Dashboard, Draws};

const BED: &str = "Target of Bed";
const SET_BED: &str = "Set Bed";
const BED_OFF: &str = "Turn Bed off";
const PAUSE: &str = "printer.print.pause";
const RESUME: &str = "printer.print.resume";
const CANCEL: &str = "printer.print.cancel";
const START: &str = "printer.print.start";
const TARGETS: [&str; 4] = ["7", "70", "110", "0"];

impl Bench {
    fn dashboard(&self) -> Entity<Dashboard> {
        self.window.read(|cx| {
            let page = self.shell.read(cx).page.clone().unwrap();

            page.read(cx).dashboard().unwrap().clone()
        })
    }

    fn question(&self) -> Option<String> {
        self.window
            .read(|cx| self.shell.read(cx).overlays.read(cx).question())
    }

    fn shows_a_picture(&mut self) -> bool {
        let dashboard = self.dashboard();

        self.window
            .read(|cx| dashboard.read(cx).shows_a_picture(cx))
    }

    fn warm_the_nozzle(&mut self, server: &Server, celsius: f64) {
        server.report(&json!({"extruder": {"temperature": celsius}}));
        self.until("the nozzle warms", |bench| bench.nozzle() == Some(celsius));
    }

    fn draws(&self) -> Draws {
        let dashboard = self.dashboard();

        self.settle();
        self.window.read(|cx| dashboard.read(cx).draws(cx))
    }
}

fn bed_set_to(server: &Server, celsius: &str) -> usize {
    server.heard(&format!(
        "SET_HEATER_TEMPERATURE HEATER=heater_bed TARGET={celsius}"
    ))
}

fn targets_sent(server: &Server) -> usize {
    TARGETS
        .iter()
        .map(|celsius| bed_set_to(server, celsius))
        .sum()
}

#[gpui::test]
fn the_print_follows_the_printer_and_is_driven_from_its_card(cx: &mut TestAppContext) {
    let server = Server::start("ready", "printing");
    let mut bench = Bench::live(cx, &server);

    assert!(bench.shows("print-name"));

    bench.click("Pause");
    bench.until("the pause is heard", |_| server.heard(PAUSE) == 1);
    server.report(&json!({
        "print_stats": {"state": "paused"},
        "pause_resume": {"is_paused": true}
    }));
    bench.until("resuming is offered", |bench| bench.shows("Resume"));

    assert!(!bench.shows("Pause"));

    bench.click("Resume");
    bench.until("the resuming is heard", |_| server.heard(RESUME) == 1);
    server.report(&json!({
        "print_stats": {"state": "complete"},
        "pause_resume": {"is_paused": false},
        "virtual_sdcard": {"progress": 1.0, "is_active": false}
    }));
    bench.until("printing it again is offered", |bench| {
        bench.shows("Print again")
    });

    assert!(!bench.shows("Cancel print"));

    bench.click("Print again");

    assert!(bench.shows("dialog"));
    assert_eq!(server.heard(START), 0);

    server.report(&json!({"print_stats": {"state": "standby", "filename": ""}}));
    bench.press("escape");
    bench.until("the card is empty", |bench| !bench.shows("print-name"));
}

#[gpui::test]
fn the_card_of_the_print_keeps_its_width_when_the_print_has_ended(cx: &mut TestAppContext) {
    let server = Server::start("ready", "printing");
    let mut bench = Bench::live(cx, &server);

    let width = |bench: &mut Bench| bench.window.debug_bounds("card Print").unwrap().size.width;

    bench.warm_the_nozzle(&server, 25.0);

    let while_printing = width(&mut bench);

    server.report(&json!({"print_stats": {"state": "complete"}}));
    bench.until("the print has ended", |bench| bench.shows("Print again"));
    bench.warm_the_nozzle(&server, 26.0);

    assert_eq!(width(&mut bench), while_printing);
}

#[gpui::test]
fn cancel_asks_by_name_before_anything_is_sent(cx: &mut TestAppContext) {
    let server = Server::start("ready", "printing");
    let mut bench = Bench::live(cx, &server);

    bench.click("Cancel print");

    assert!(bench.shows("dialog"));
    assert_eq!(bench.question(), Some("Cancel benchy.gcode?".to_owned()));

    bench.press("escape");

    assert!(!bench.shows("dialog"));
    assert_eq!(server.heard(CANCEL), 0);
}

#[gpui::test]
fn a_temperature_redraws_its_own_row_and_nothing_else(cx: &mut TestAppContext) {
    let server = Server::start("ready", "printing");
    let mut bench = Bench::live(cx, &server);

    bench.until("the picture is shown", Bench::shows_a_picture);
    bench.warm_the_nozzle(&server, 25.0);

    let before = bench.draws();

    for celsius in [30.0, 40.0, 50.0] {
        bench.warm_the_nozzle(&server, celsius);
    }

    let after = bench.draws();

    let redrawn: Vec<_> = before
        .rows
        .iter()
        .zip(&after.rows)
        .map(|(before, after)| after > before)
        .collect();

    assert_eq!(redrawn, [true, false]);
    assert_eq!((after.print, after.chart), (before.print, before.chart));
}

#[gpui::test]
fn a_target_is_sent_when_it_is_entered_and_never_while_it_is_typed(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let mut bench = Bench::live(cx, &server);

    bench.click(BED);
    bench.window.simulate_input("700");
    bench.press("enter");

    assert_eq!(targets_sent(&server), 0);

    bench.press("backspace");

    assert_eq!(targets_sent(&server), 0);

    bench.press("enter");
    bench.until("the bed is set", |_| bed_set_to(&server, "70") == 1);
    server.report(&json!({"heater_bed": {"target": 70.0}}));

    bench.click("chart");
    bench.click(BED);
    bench.window.simulate_input("110");
    bench.click(SET_BED);
    bench.until("the bed is set by the button", |_| {
        bed_set_to(&server, "110") == 1
    });

    bench.click(BED_OFF);
    bench.until("the bed is switched off", |_| bed_set_to(&server, "0") == 1);

    assert_eq!(targets_sent(&server), 3);
}

#[gpui::test]
fn nothing_can_be_pressed_on_what_is_old(cx: &mut TestAppContext) {
    let mut server = Server::start("ready", "printing");

    let mut bench = Bench::live(cx, &server);

    server.go_away();
    bench.until("what is shown is old", |bench| bench.is_old());

    assert!(bench.shows("print-name"));

    for pressed in ["Pause", "Cancel print", BED_OFF] {
        bench.click(pressed);

        assert!(!bench.shows("dialog"), "{pressed}");
    }

    server.come_back();
    bench.until("the printer is followed", |bench| !bench.is_old());

    assert_eq!([PAUSE, CANCEL].map(|method| server.heard(method)), [0, 0]);
    assert_eq!(targets_sent(&server), 0);
}

#[gpui::test]
fn the_picture_of_what_is_printed_is_fetched_and_shown(cx: &mut TestAppContext) {
    let server = Server::start("ready", "printing");
    let mut bench = Bench::live(cx, &server);

    bench.until("the picture is shown", Bench::shows_a_picture);
}
