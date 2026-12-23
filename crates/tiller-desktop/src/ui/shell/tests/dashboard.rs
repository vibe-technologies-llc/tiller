use gpui::{Entity, Modifiers, MouseButton, TestAppContext, point, px, size};
use serde_json::{Value, json};

use super::{Bench, server::Server};
use crate::ui::pages::{Dashboard, Draws};

const BED: &str = "Target of Bed";
const SET_BED: &str = "Set Bed";
const BED_OFF: &str = "Turn Bed off";
const PAUSE: &str = "printer.print.pause";
const RESUME: &str = "printer.print.resume";
const CANCEL: &str = "printer.print.cancel";
const START: &str = "printer.print.start";
const PUT_BACK: &str = "RESTORE_GCODE_STATE NAME=tiller_move";
const HOME_X: &str = "Home X";
const X_FORTH: &str = "Move X by +10 mm";
const X_FAR_BACK: &str = "Move X by -50 mm";
const X_FAR: &str = "Step of X and Y, mm 50";
const Z_FORTH: &str = "Move Z by +1 mm";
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

    fn whole_page(cx: &mut TestAppContext, server: &Server) -> Self {
        let bench = Self::live(cx, server);

        bench.window.simulate_resize(size(px(1280.0), px(1600.0)));
        bench.settle();
        bench
    }

    fn move_the_head(&mut self, server: &Server, x: f64) {
        server.report(&standing_at(x));
        self.until("the head has moved", |bench| {
            bench.positions()[0] == format!("{x:.2}")
        });
    }

    fn positions(&self) -> Vec<String> {
        let dashboard = self.dashboard();

        self.window.read(|cx| dashboard.read(cx).positions(cx))
    }

    fn z_offset(&self) -> String {
        let dashboard = self.dashboard();

        self.window.read(|cx| dashboard.read(cx).z_offset(cx))
    }

    fn draws(&self) -> Draws {
        let dashboard = self.dashboard();

        self.settle();
        self.window.read(|cx| dashboard.read(cx).draws(cx))
    }
}

fn moved(letter: char, millimetres: i32, a_minute: u32, mode: &str) -> String {
    format!(
        "SAVE_GCODE_STATE NAME=tiller_move\n{mode}\nG1 {letter}{millimetres} F{a_minute}\n{PUT_BACK}"
    )
}

fn standing_at(x: f64) -> Value {
    json!({"gcode_move": {
        "gcode_position": [x, 90.0, 5.0, 0.0],
        "homing_origin": [0.0, 0.0, 0.0, 0.0]
    }})
}

fn homed(axes: &str) -> Value {
    json!({"toolhead": {
        "homed_axes": axes,
        "position": [100.0, 90.0, 5.0, 0.0],
        "axis_minimum": [0.0, 0.0, -2.0, 0.0],
        "axis_maximum": [235.0, 235.0, 250.0, 0.0]
    }})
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
    assert_eq!((after.tuning, after.axes), (before.tuning, before.axes));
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

#[gpui::test]
fn a_jog_and_an_extrusion_send_what_their_step_says(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let mut bench = Bench::whole_page(cx, &server);

    server.report(&homed("xyz"));
    server.report(&standing_at(100.0));
    server.report(&json!({"extruder": {"can_extrude": true}}));
    bench.until("the axes are homed", |bench| {
        bench.positions() == ["100.00", "90.00", "5.00"]
    });

    bench.click(X_FORTH);
    bench.click(X_FAR);
    bench.click(X_FAR_BACK);
    bench.click("Extrude 10 mm");
    bench.click("Retract 10 mm");

    let expected = [
        moved('X', 10, 6000, "G91"),
        moved('X', -50, 6000, "G91"),
        moved('E', 10, 300, "M83"),
        moved('E', -10, 300, "M83"),
    ];

    bench.until("every move is heard", |_| {
        expected.iter().all(|script| server.heard(script) == 1)
    });
    bench.until("the state is put back after each", |_| {
        server.heard(PUT_BACK) == expected.len()
    });
}

#[gpui::test]
fn an_axis_not_homed_shows_a_dash_and_is_not_moved(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let mut bench = Bench::whole_page(cx, &server);

    server.report(&homed("xy"));
    server.report(&standing_at(100.0));
    bench.until("two axes are homed", |bench| {
        bench.positions() == ["100.00", "90.00", "–"]
    });

    bench.click(Z_FORTH);
    bench.click(HOME_X);
    bench.until("the homing is heard", |_| server.heard("G28 X") == 1);

    assert_eq!(server.heard(PUT_BACK), 0);
}

#[gpui::test]
fn a_moving_position_redraws_its_own_axis_and_nothing_else(cx: &mut TestAppContext) {
    let server = Server::start("ready", "printing");
    let mut bench = Bench::whole_page(cx, &server);

    bench.until("the picture is shown", Bench::shows_a_picture);
    server.report(&homed("xyz"));
    bench.move_the_head(&server, 100.0);
    bench.move_the_head(&server, 100.5);

    let before = bench.draws();

    for x in [101.0, 102.0, 103.0] {
        bench.move_the_head(&server, x);
    }

    let after = bench.draws();
    let redrawn: Vec<_> = before
        .axes
        .iter()
        .zip(&after.axes)
        .map(|(before, after)| after > before)
        .collect();

    assert_eq!(redrawn, [true, false, false]);
    assert_eq!(
        (after.print, after.tuning, after.chart, after.rows),
        (before.print, before.tuning, before.chart, before.rows)
    );
}

#[gpui::test]
fn the_z_offset_is_tuned_during_a_print_and_follows_the_printer(cx: &mut TestAppContext) {
    let server = Server::start("ready", "printing");
    let mut bench = Bench::whole_page(cx, &server);

    assert_eq!(bench.z_offset(), "–");

    server.report(&homed("xyz"));
    server.report(&standing_at(100.0));
    bench.until("the offset is known", |bench| {
        bench.z_offset() == "0.000 mm"
    });

    bench.click("Nozzle 0.01 mm closer to the bed");
    bench.click("Nozzle 0.01 mm closer to the bed");
    bench.until("both presses are heard", |_| {
        server.heard("SET_GCODE_OFFSET Z_ADJUST=-0.01 MOVE=1") == 2
    });

    server.report(&json!({"gcode_move": {"homing_origin": [0.0, 0.0, -0.02, 0.0]}}));
    bench.until("the offset is shown", |bench| {
        bench.z_offset() == "-0.020 mm"
    });
}

#[gpui::test]
fn the_speed_is_sent_when_its_slider_is_let_go(cx: &mut TestAppContext) {
    let server = Server::start("ready", "printing");
    let mut bench = Bench::whole_page(cx, &server);

    let track = bench.window.debug_bounds("Speed").unwrap();
    let past_the_end = track.center() + point(px(5000.0), px(0.0));
    let nothing_held = Modifiers::default();

    bench
        .window
        .simulate_mouse_down(track.center(), MouseButton::Left, nothing_held);
    bench
        .window
        .simulate_mouse_move(past_the_end, MouseButton::Left, nothing_held);
    bench.settle();

    assert_eq!(server.heard("M220 S200"), 0);

    bench
        .window
        .simulate_mouse_up(past_the_end, MouseButton::Left, nothing_held);
    bench.until("the speed is heard", |_| server.heard("M220 S200") == 1);
}
