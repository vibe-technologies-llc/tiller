use std::time::Duration;

use gpui::{
    Entity, Modifiers, MouseButton, TestAppContext, TestBackgroundExecutorExt as _, point, px, size,
};
use serde_json::{Value, json};
use tiller_client::{Phase, ShownOutput};

use super::{
    Bench, WELL_AFTER_A_RELEASE,
    server::Server,
    signing_in::{WAYS, Way},
};
use crate::ui::pages::{Dashboard, Draws};

const BED: &str = "Target of Bed";
const SET_BED: &str = "Set Bed";
const BED_OFF: &str = "Turn Bed off";
const ONE_SHOT: &str = "access.oneshot_token";
const PAUSE: &str = "printer.print.pause";
const RESUME: &str = "printer.print.resume";
const CANCEL: &str = "printer.print.cancel";
const START: &str = "printer.print.start";
const PUT_BACK: &str = "RESTORE_GCODE_STATE NAME=tiller_move";
pub(super) const HOME_X: &str = "Home X";
const LENGTH: &str = "Length of filament, mm";
const X_FORTH: &str = "Move X by +10 mm";
const X_FAR_BACK: &str = "Move X by -50 mm";
const X_FAR: &str = "Step of X and Y, mm 50";
const Z_FORTH: &str = "Move Z by +1 mm";
const BRIGHTNESS: &str = "Brightness";
const UNTIL_IT_SHOWS_THE_REPORT: Duration = Duration::from_secs(1);
const MOST_STOPS: usize = 80;
const TARGETS: [&str; 4] = ["7", "70", "110", "0"];

impl Bench {
    pub(super) fn dashboard(&self) -> Entity<Dashboard> {
        self.window.read(|cx| {
            let page = self.shell.read(cx).page.clone().unwrap();

            page.read(cx).dashboard().unwrap().clone()
        })
    }

    fn shows_a_picture(&mut self) -> bool {
        let dashboard = self.dashboard();

        self.window
            .read(|cx| dashboard.read(cx).shows_a_picture(cx))
    }

    pub(super) fn whole_page(cx: &mut TestAppContext, server: &Server) -> Self {
        let bench = Self::live(cx, server);

        bench.window.simulate_resize(size(px(1280.0), px(1600.0)));
        bench.settle();
        bench
    }

    pub(super) fn tabs_to(&mut self, selector: &'static str) {
        for _ in 0..MOST_STOPS {
            let focused = self.tab_to_the_next("tab");
            let sought = self.window.debug_bounds(selector).unwrap();

            if sought.contains(&focused.center())
                && focused.size.width >= sought.size.width - px(4.0)
            {
                return;
            }
        }

        panic!("tab never reached {selector:?}");
    }

    pub(super) fn equipped(cx: &mut TestAppContext, server: &Server) -> Self {
        let bench = Self::live(cx, server);

        bench.window.simulate_resize(size(px(1280.0), px(2400.0)));
        bench.settle();
        bench
    }

    fn drag_to_the_middle(&mut self, slider: &'static str) {
        let track = self.window.debug_bounds(slider).unwrap();
        let nothing_held = Modifiers::default();

        self.window
            .simulate_mouse_down(track.origin, MouseButton::Left, nothing_held);
        self.window
            .simulate_mouse_move(track.center(), MouseButton::Left, nothing_held);
        self.settle();
    }

    fn let_go_of(&mut self, slider: &'static str) {
        let track = self.window.debug_bounds(slider).unwrap();

        self.window
            .simulate_mouse_up(track.center(), MouseButton::Left, Modifiers::default());
        self.settle();
    }

    fn has_the_pin_on(&mut self) -> bool {
        let connection = self.connection().unwrap();

        self.window.read(|cx| {
            connection
                .read(cx)
                .read(|session| ShownOutput::of(session, "output_pin psu").is_on())
        })
    }

    fn turn_the_fan_and_the_light(&mut self, server: &Server, rpm: f64, blue: f64) {
        let before = self.draws();

        server.report(&json!({"fan": {"rpm": rpm}}));
        self.until("the fan is drawn", |bench| {
            bench.draws().outputs[0] > before.outputs[0]
        });
        server.report(&json!({"neopixel hood": {"color_data": [[0.0, 0.0, blue, 0.0]]}}));
        self.until("the light is drawn", |bench| {
            bench.draws().lights[0] > before.lights[0]
        });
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

    pub(super) fn draws(&self) -> Draws {
        let dashboard = self.dashboard();

        self.settle();
        self.window.read(|cx| dashboard.read(cx).draws(cx))
    }

    fn filament_entities(&self) -> Vec<gpui::EntityId> {
        let dashboard = self.dashboard();

        self.window
            .read(|cx| dashboard.read(cx).filament_entities(cx))
    }
}

const PARTS: [&str; 3] = ["BENCHY_0", "BENCHY_1", "BENCHY_2"];
const SUMMARY: &str = "3 parts";
const LEAVE_OUT_SECOND: &str = "Leave out BENCHY_1";

fn scripts_of_leaving_out(server: &Server) -> Vec<String> {
    server.heard_of("EXCLUDE_OBJECT")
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

    bench.until_nothing_is_asked_any_more(&server);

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

    assert_eq!(server.heard(ONE_SHOT), 0);
}

#[gpui::test]
fn a_picture_behind_a_login_is_shown_with_a_new_token_each_time(cx: &mut TestAppContext) {
    for way in WAYS {
        shows_the_picture_behind_a_login(cx, way);
    }
}

fn shows_the_picture_behind_a_login(cx: &mut TestAppContext, way: Way) {
    let mut server = Server::start("ready", "printing");

    server.force_logins();

    let mut bench = Bench::signed_in(cx, &server, way);

    bench.until("the picture is shown", Bench::shows_a_picture);

    let first = server.tokens_spent_on_pictures();

    server.go_away();
    bench.until("the link is down", |bench| {
        bench.phase() == Some(Phase::Offline)
    });
    server.change_the_files();
    server.come_back();
    bench.until("the changed picture is fetched and shown", |bench| {
        server.tokens_spent_on_pictures() > first && bench.shows_a_picture()
    });

    assert_eq!(server.pictures_refused(), 0, "{way:?}");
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
fn any_length_can_be_typed_and_one_that_is_refused_moves_nothing(cx: &mut TestAppContext) {
    let server = Server::equipped("standby");
    let mut bench = Bench::equipped(cx, &server);
    let extruded = |script: &str| {
        server.heard(&format!(
            "SAVE_GCODE_STATE NAME=tiller_move\nM83\nG1 E{script} F300\n{PUT_BACK}"
        ))
    };

    server.report(&homed("xyz"));
    server.report(&standing_at(100.0));
    server.report(&json!({"extruder": {"can_extrude": true}}));
    bench.until("the axes are homed", |bench| {
        bench.positions() == ["100.00", "90.00", "5.00"]
    });

    bench.click(LENGTH);
    bench.window.simulate_input("7.5");
    bench.click("Extrude 7.5 mm");
    bench.until("the typed length is heard", |_| extruded("7.5") == 1);

    let tuning = bench.bounds_of("card Extrude and tune");
    let outputs = bench.bounds_of("card Fans and outputs");

    bench.click(LENGTH);
    bench.window.simulate_input("abc");
    bench.settle();

    assert!(bench.shows("Not a number"));
    assert_eq!(
        bench.bounds_of("card Fans and outputs").top()
            - bench.bounds_of("card Extrude and tune").bottom(),
        outputs.top() - tuning.bottom()
    );

    bench.click("Extrude 7.5 mm");
    bench.settle();

    assert_eq!(extruded("7.5"), 1);

    bench.click(LENGTH);
    bench.press("escape");
    bench.click("Extrude 7.5 mm");
    bench.until("the last good length counts again", |_| {
        extruded("7.5") == 2
    });
}

#[gpui::test]
fn a_speed_is_typed_to_a_tenth_and_one_out_of_reach_is_not_sent(cx: &mut TestAppContext) {
    let server = Server::start("ready", "printing");
    let mut bench = Bench::whole_page(cx, &server);

    bench.click("value of Speed");
    bench.window.simulate_input("900");
    bench.press("enter");
    bench.settle();

    assert!(bench.shows("misfit Speed"));
    assert_eq!(server.heard("M220 S900"), 0);

    bench.press("escape");
    bench.click("value of Speed");
    bench.window.simulate_input("103.5");
    bench.press("enter");
    bench.until("the speed is heard", |_| server.heard("M220 S103.5") == 1);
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

    bench.until_nothing_is_asked_any_more(&server);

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
fn a_tuned_z_offset_is_kept_after_the_print_and_only_once_it_is_agreed_to(cx: &mut TestAppContext) {
    let server = Server::start("ready", "printing");
    let mut bench = Bench::whole_page(cx, &server);
    let saved = "Z_OFFSET_APPLY_ENDSTOP\nSAVE_CONFIG";

    server.report(&standing_at(100.0));
    server.report(&json!({
        "configfile": {"settings": {
            "stepper_z": {"endstop_pin": "^PA1", "position_endstop": 0.5}
        }}
    }));
    bench.until("the offset is known", |bench| {
        bench.z_offset() == "0.000 mm"
    });

    assert!(!bench.shows("Keep the Z offset"));

    server.report(&json!({"gcode_move": {"homing_origin": [0.0, 0.0, -0.05, 0.0]}}));
    bench.until("the offset can be kept", |bench| {
        bench.shows("Keep the Z offset")
    });
    bench.click("Keep the Z offset");

    assert!(!bench.shows("Keep"));

    server.report(&json!({"print_stats": {"state": "complete"}}));
    bench.until("the print is over", |bench| bench.shows("Print again"));
    bench.click("Keep the Z offset");

    assert_eq!(server.heard(saved), 0);

    bench.click("Keep");
    bench.until("it is saved", |_| server.heard(saved) == 1);
}

#[gpui::test]
fn a_shutdown_that_waits_for_the_print_is_called_off_with_one_press(cx: &mut TestAppContext) {
    let server = Server::start("ready", "printing");
    let mut bench = Bench::whole_page(cx, &server);
    let changed = "notify_tiller_power_waiting_changed";

    assert!(!bench.shows("what follows the print"));

    server.tell(
        changed,
        &json!([{"waiting": {"change": "shutdown", "filename": "benchy.gcode"}}]),
    );
    bench.until("it is shown", |bench| bench.shows("what follows the print"));
    bench.click("Call it off");
    bench.until("it is called off", |_| {
        server.heard("tiller.power.call_off") == 1
    });

    server.tell(changed, &json!([{"waiting": null}]));
    bench.until("it is gone", |bench| !bench.shows("what follows the print"));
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

#[gpui::test]
fn a_light_is_dimmed_with_one_command_once_its_slider_is_let_go(cx: &mut TestAppContext) {
    let server = Server::equipped("printing");
    let mut bench = Bench::equipped(cx, &server);

    server.report(&json!({"neopixel strip": null}));
    bench.drag_to_the_middle(BRIGHTNESS);

    assert_eq!(server.heard_of("SET_LED"), Vec::<String>::new());

    bench.let_go_of(BRIGHTNESS);
    bench.until("the light is heard", |_| {
        !server.heard_of("SET_LED").is_empty()
    });

    assert_eq!(
        server.heard_of("SET_LED"),
        ["SET_LED LED=strip RED=0.5 GREEN=0.5 BLUE=0.5 SYNC=0"]
    );
}

#[gpui::test]
fn a_colour_is_set_for_one_led_or_for_all(cx: &mut TestAppContext) {
    let server = Server::equipped("printing");
    let mut bench = Bench::equipped(cx, &server);

    bench.click("Colour of Strip");
    bench.click("Orange");
    bench.until("the orange is heard", |_| {
        server.heard_of("SET_LED").len() == 1
    });
    bench.click("What to set One LED");
    bench.click("Raise LED");
    bench.click("Purple");
    bench.until("the purple is heard", |_| {
        server.heard_of("SET_LED").len() == 2
    });

    assert_eq!(
        server.heard_of("SET_LED"),
        [
            "SET_LED LED=strip RED=1 GREEN=0.4 BLUE=0 SYNC=0",
            "SET_LED LED=strip RED=0.6 GREEN=0 BLUE=1 INDEX=2 SYNC=0"
        ]
    );
}

#[gpui::test]
fn a_pin_is_switched_from_its_row(cx: &mut TestAppContext) {
    let server = Server::equipped("printing");
    let mut bench = Bench::equipped(cx, &server);

    bench.click("Psu");
    bench.until("the pin is heard", |_| {
        server.heard("SET_PIN PIN=psu VALUE=1") == 1
    });
    server.report(&json!({"output_pin psu": {"value": 1.0}}));
    bench.until("the pin is on", Bench::has_the_pin_on);
    bench
        .window
        .executor()
        .advance_clock(UNTIL_IT_SHOWS_THE_REPORT);
    bench.settle();
    bench.click("Psu");
    bench.until("the pin is heard again", |_| {
        server.heard("SET_PIN PIN=psu VALUE=0") == 1
    });
}

#[gpui::test]
fn a_fan_klipper_drives_has_no_slider(cx: &mut TestAppContext) {
    let server = Server::equipped("standby");
    let mut bench = Bench::equipped(cx, &server);

    assert!(bench.shows("Part fan"));
    assert!(bench.shows("output Hotend"));
    assert!(!bench.shows("Hotend"));
}

#[gpui::test]
fn a_macro_is_run_with_what_was_typed_and_without_what_was_not(cx: &mut TestAppContext) {
    let server = Server::equipped("standby");
    let mut bench = Bench::equipped(cx, &server);

    assert!(!bench.shows("macro _INSIDE"));

    bench.click("Run PARK");
    bench.until("the plain macro is heard", |_| server.heard("PARK") == 1);
    bench.click("Run LOAD");
    bench.until("one with parameters runs without them", |_| {
        server.heard("LOAD") == 1
    });
    bench.click("Parameters of LOAD");
    bench.click("NAME");
    bench.window.simulate_input("red; pla");
    bench.press("enter");

    assert_eq!(server.heard_of("LOAD"), ["LOAD"]);

    for _ in "; pla".chars() {
        bench.press("backspace");
    }

    bench.press("enter");
    bench.until("the macro is heard", |_| server.heard("LOAD NAME=red") == 1);
    bench.until("the button does the same", |bench| {
        bench.click("Run LOAD");
        server.heard("LOAD NAME=red") > 1
    });
}

#[gpui::test]
fn a_reading_of_an_output_or_a_light_redraws_its_own_row(cx: &mut TestAppContext) {
    let server = Server::equipped("printing");
    let mut bench = Bench::equipped(cx, &server);

    bench.until("the picture is shown", Bench::shows_a_picture);

    bench.turn_the_fan_and_the_light(&server, 1_250.0, 0.5);

    bench.until_nothing_is_asked_any_more(&server);

    let before = bench.draws();

    bench.turn_the_fan_and_the_light(&server, 1_300.0, 1.0);

    let after = bench.draws();

    assert!(after.outputs[0] > before.outputs[0]);
    assert_eq!(after.outputs[1..], before.outputs[1..]);
    assert_eq!(after.lights[1..], before.lights[1..]);
    assert_eq!(
        Draws {
            outputs: before.outputs.clone(),
            lights: before.lights.clone(),
            ..after
        },
        before
    );
}

#[gpui::test]
fn a_reason_that_all_of_a_card_shares_stands_in_it_once(cx: &mut TestAppContext) {
    const SAID: [&str; 3] = [
        "said once in Extrude and tune",
        "said once in Fans and outputs",
        "said once in Lights",
    ];
    const BELOW: [&str; 6] = [
        "reason Speed",
        "reason Flow",
        "reason Part fan",
        "reason Exhaust",
        "reason Brightness",
        "readiness to extrude",
    ];

    let server = Server::equipped("standby");
    let mut bench = Bench::equipped(cx, &server);

    assert!(SAID.iter().all(|line| !bench.shows(line)));
    assert!(bench.shows("readiness to extrude"));

    server.report(&json!({"webhooks": {"state": "shutdown", "state_message": "Stopped"}}));
    bench.until("the lights say it", |bench| bench.shows(SAID[2]));

    for line in SAID {
        assert!(bench.shows(line), "{line}");
    }

    for line in BELOW {
        assert!(!bench.shows(line), "{line}");
    }
}

#[gpui::test]
fn a_printer_without_them_has_no_card_for_outputs_lights_or_macros(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let mut bench = Bench::equipped(cx, &server);

    for card in ["card Fans and outputs", "card Lights", "card Macros"] {
        assert!(!bench.shows(card), "{card}");
    }
}

#[gpui::test]
fn a_file_without_labels_has_no_list_of_parts(cx: &mut TestAppContext) {
    let server = Server::that_labels_parts("printing", &[]);
    let mut bench = Bench::live(cx, &server);

    assert!(bench.shows("print-name"));
    assert!(!bench.shows("0 parts"));
    assert!(!bench.shows("parts"));
}

#[gpui::test]
fn the_parts_are_closed_at_first_and_open_by_a_click(cx: &mut TestAppContext) {
    let server = Server::that_labels_parts("printing", &PARTS);
    let mut bench = Bench::whole_page(cx, &server);

    bench.until("the summary is shown", |bench| bench.shows(SUMMARY));

    assert!(!bench.shows("parts"));
    assert!(!bench.shows(LEAVE_OUT_SECOND));

    bench.click(SUMMARY);

    assert!(bench.shows("parts"));
    assert!(bench.shows("BENCHY_0, Printing now"));
    assert!(bench.shows("BENCHY_1"));
    assert!(bench.shows(LEAVE_OUT_SECOND));

    bench.click(SUMMARY);

    assert!(!bench.shows("parts"));
}

#[gpui::test]
fn the_parts_are_opened_and_one_left_out_by_keys_alone(cx: &mut TestAppContext) {
    let server = Server::that_labels_parts("printing", &PARTS);
    let mut bench = Bench::whole_page(cx, &server);

    bench.until("the summary is shown", |bench| bench.shows(SUMMARY));
    bench.tabs_to(SUMMARY);
    bench.press("enter");

    assert!(bench.shows("parts"));

    bench.tabs_to("Leave out BENCHY_0");
    bench.press("enter");

    assert_eq!(bench.question(), Some("Leave out BENCHY_0?".to_owned()));
    assert!(bench.focus_is_in_the_dialog());

    bench.press("tab");
    bench.press("enter");
    bench.until("the part is left out", |_| {
        scripts_of_leaving_out(&server) == ["EXCLUDE_OBJECT NAME=BENCHY_0"]
    });
    server.report(&json!({"exclude_object": {"excluded_objects": ["BENCHY_0"]}}));
    bench.until("the row says so", |bench| bench.shows("BENCHY_0, Left out"));

    bench.waits(WELL_AFTER_A_RELEASE);
    bench.press("enter");

    assert!(!bench.shows("parts"), "the focus went to the summary");
}

#[gpui::test]
fn leaving_a_part_out_asks_sends_one_script_and_the_row_says_so(cx: &mut TestAppContext) {
    let server = Server::that_labels_parts("printing", &PARTS);
    let mut bench = Bench::whole_page(cx, &server);

    bench.click(SUMMARY);
    bench.click(LEAVE_OUT_SECOND);

    assert_eq!(bench.question(), Some("Leave out BENCHY_1?".to_owned()));
    assert_eq!(scripts_of_leaving_out(&server), Vec::<String>::new());

    bench.click("Leave out");
    bench.until("the script is heard", |_| {
        !scripts_of_leaving_out(&server).is_empty()
    });
    server.report(&json!({"exclude_object": {"excluded_objects": ["BENCHY_1"]}}));
    bench.until("the row says so", |bench| bench.shows("BENCHY_1, Left out"));

    assert!(bench.shows("3 parts, 1 left out"));
    assert!(!bench.shows(LEAVE_OUT_SECOND));
    assert_eq!(
        scripts_of_leaving_out(&server),
        ["EXCLUDE_OBJECT NAME=BENCHY_1"]
    );
}

#[gpui::test]
fn keeping_a_part_sends_nothing(cx: &mut TestAppContext) {
    let server = Server::that_labels_parts("printing", &PARTS);
    let mut bench = Bench::whole_page(cx, &server);

    bench.click(SUMMARY);
    bench.click(LEAVE_OUT_SECOND);
    bench.click("Keep it");

    assert!(!bench.shows("dialog"));

    bench.until_nothing_is_asked_any_more(&server);

    assert_eq!(scripts_of_leaving_out(&server), Vec::<String>::new());
    assert!(bench.shows(LEAVE_OUT_SECOND));
}

#[gpui::test]
fn a_long_list_of_parts_scrolls_in_a_box_of_its_own_and_follows_the_keys(cx: &mut TestAppContext) {
    const LAST: &str = "Leave out CLIP_12";

    let names = [
        "CLIP_1", "CLIP_2", "CLIP_3", "CLIP_4", "CLIP_5", "CLIP_6", "CLIP_7", "CLIP_8", "CLIP_9",
        "CLIP_10", "CLIP_11", "CLIP_12",
    ];
    let server = Server::that_labels_parts("printing", &names);
    let mut bench = Bench::whole_page(cx, &server);

    bench.click("12 parts");

    let list = bench.window.debug_bounds("parts").unwrap();

    assert!(list.size.height <= px(320.0));
    assert!(!list.contains(&bench.window.debug_bounds(LAST).unwrap().center()));

    bench.tabs_to(LAST);

    let list = bench.window.debug_bounds("parts").unwrap();

    assert!(list.contains(&bench.window.debug_bounds(LAST).unwrap().center()));
}

#[gpui::test]
fn a_printer_without_filament_sensors_draws_no_filament_list(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let mut bench = Bench::whole_page(cx, &server);

    assert!(!bench.shows("filament-sensors"));
}

#[gpui::test]
fn a_filament_sensor_is_switched_and_follows_state_changes_without_replacing_its_row(
    cx: &mut TestAppContext,
) {
    let server = Server::with_filament_sensors(
        "ready",
        "printing",
        &json!({
            "filament_switch_sensor runout": {"enabled": true, "filament_detected": true},
            "filament_motion_sensor clog": {"enabled": true, "filament_detected": false}
        }),
    );
    let mut bench = Bench::whole_page(cx, &server);

    bench.until("the picture is shown", Bench::shows_a_picture);
    bench.until_nothing_is_asked_any_more(&server);

    assert!(bench.shows("filament-sensors"));
    assert!(bench.shows("filament Runout: Filament"));
    assert!(bench.shows("filament Clog: No filament"));

    let entities_before = bench.filament_entities();

    bench.click("Runout");
    bench.until("turning off is heard", |_| {
        server.heard("SET_FILAMENT_SENSOR SENSOR=runout ENABLE=0") == 1
    });
    server.report(&json!({
        "filament_switch_sensor runout": {"enabled": false, "filament_detected": true}
    }));
    bench.until("the row says off", |bench| {
        bench.shows("filament Runout: Off")
    });

    assert_eq!(bench.filament_entities(), entities_before);

    bench
        .window
        .executor()
        .advance_clock(UNTIL_IT_SHOWS_THE_REPORT);
    bench.settle();
    bench.click("Runout");
    bench.until("turning on is heard", |_| {
        server.heard("SET_FILAMENT_SENSOR SENSOR=runout ENABLE=1") == 1
    });
    server.report(&json!({
        "filament_switch_sensor runout": {"enabled": true, "filament_detected": true}
    }));
    bench.until("the row says filament again", |bench| {
        bench.shows("filament Runout: Filament")
    });

    let draws_before = bench.draws();

    server.report(&json!({
        "filament_switch_sensor runout": {"enabled": true, "filament_detected": false}
    }));
    bench.until("the row says no filament", |bench| {
        bench.shows("filament Runout: No filament")
    });

    let draws_after = bench.draws();

    assert_eq!(bench.filament_entities(), entities_before);
    assert_eq!(draws_after.filaments[0], draws_before.filaments[0]);
    assert!(draws_after.filaments[1] > draws_before.filaments[1]);
}

#[gpui::test]
fn a_filament_sensor_switch_is_refused_while_klipper_is_not_ready(cx: &mut TestAppContext) {
    let server = Server::with_filament_sensors(
        "shutdown",
        "standby",
        &json!({
            "filament_switch_sensor runout": {"enabled": true, "filament_detected": true}
        }),
    );
    let mut bench = Bench::whole_page(cx, &server);

    assert!(bench.shows("filament Runout: Filament"));

    bench.click("Runout");
    bench.until_nothing_is_asked_any_more(&server);

    assert_eq!(server.heard_of("SET_FILAMENT_SENSOR"), Vec::<String>::new());
}

#[gpui::test]
fn several_filament_sensors_with_long_names_grow_the_narrow_card_without_clipping(
    cx: &mut TestAppContext,
) {
    let bare = Server::start("ready", "standby");
    let mut bare_bench = Bench::live(cx, &bare);

    bare_bench
        .window
        .simulate_resize(size(px(720.0), px(1200.0)));
    bare_bench.settle();

    let bare_card = bare_bench.window.debug_bounds("card Temperatures").unwrap();

    let equipped = Server::with_filament_sensors(
        "ready",
        "standby",
        &json!({
            "filament_switch_sensor runout": {"enabled": true, "filament_detected": true},
            "filament_motion_sensor clog": {"enabled": true, "filament_detected": false},
            "filament_switch_sensor upper_left_mmu_feeder_runout_sensor_bay_three": {
                "enabled": false,
                "filament_detected": false
            }
        }),
    );
    let mut bench = Bench::live(cx, &equipped);

    bench.window.simulate_resize(size(px(720.0), px(1200.0)));
    bench.settle();

    let card = bench.window.debug_bounds("card Temperatures").unwrap();

    assert!(card.size.height >= bare_card.size.height + px(132.0));

    for selector in [
        "filament Runout: Filament",
        "filament Clog: No filament",
        "filament Upper left mmu feeder runout sensor bay three: Off",
    ] {
        let row = bench.window.debug_bounds(selector).unwrap();

        assert!(row.origin.x >= card.origin.x, "{selector}");
        assert!(row.right() <= card.right(), "{selector}");
        assert!(row.bottom() <= card.bottom(), "{selector}");
    }
}

#[gpui::test]
fn long_axis_positions_stay_on_one_line_at_every_card_width(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let mut bench = Bench::whole_page(cx, &server);

    server.report(&json!({
        "toolhead": {
            "homed_axes": "xyz",
            "position": [-1234.56, -1234.56, -1234.56, 0.0],
        },
        "gcode_move": {
            "gcode_position": [-1234.56, -1234.56, -1234.56, 0.0],
            "homing_origin": [0.0, 0.0, 0.0, 0.0],
        }
    }));
    bench.until("long positions appear", |bench| {
        bench.positions() == ["-1234.56", "-1234.56", "-1234.56"]
    });

    for width in [
        720.0, 840.0, 960.0, 1080.0, 1180.0, 1200.0, 1280.0, 1360.0, 1440.0, 1600.0,
    ] {
        bench.window.simulate_resize(size(px(width), px(1800.0)));
        bench.settle();

        let card = bench.window.debug_bounds("card Move").unwrap();

        for (row_name, position_name, home) in [
            ("axis X", "position X", "Home X"),
            ("axis Y", "position Y", "Home Y"),
            ("axis Z", "position Z", "Home Z"),
        ] {
            let row = bench.window.debug_bounds(row_name).unwrap();
            let position = bench.window.debug_bounds(position_name).unwrap();
            let home_button = bench.window.debug_bounds(home).unwrap();

            assert!(
                position.size.height <= px(26.0),
                "width {width} {position_name}: position height {:?} wrapped",
                position.size.height
            );
            assert!(
                position.top() >= row.top() && position.bottom() <= row.bottom(),
                "width {width} {position_name}: position {position:?} escaped row {row:?}"
            );
            assert!(
                position.right() <= home_button.left(),
                "width {width} {position_name}: position {position:?} overlapped home {home_button:?}"
            );
            assert!(
                row.right() <= card.right(),
                "width {width} {row_name}: row {row:?} escaped card {card:?}"
            );
        }
    }
}

#[gpui::test]
fn wide_move_card_rows_stand_level_with_the_pads_and_narrow_keeps_close_rows(
    cx: &mut TestAppContext,
) {
    let server = Server::start("ready", "standby");
    let mut bench = Bench::whole_page(cx, &server);

    bench.window.simulate_resize(size(px(1440.0), px(1800.0)));
    bench.settle();

    let assert_level = |bench: &mut Bench| {
        let pairs = [
            ("axis X", "Move Y by +10 mm"),
            ("axis Y", "Move X by -10 mm"),
            ("axis Z", "Move Y by -10 mm"),
            ("Home all", "Step of X and Y, mm 10"),
        ];

        for (right, left) in pairs {
            let right_box = bench.window.debug_bounds(right).unwrap();
            let left_box = bench.window.debug_bounds(left).unwrap();

            let diff = (f32::from(right_box.center().y) - f32::from(left_box.center().y)).abs();

            assert!(
                diff <= 0.5,
                "{right} ({:?}) not level with {left} ({:?})",
                right_box.center().y,
                left_box.center().y
            );
        }
    };

    assert_level(&mut bench);

    bench.click("Step of X and Y, mm");
    bench.type_text("0");
    bench.settle();
    assert_level(&mut bench);

    bench.window.simulate_resize(size(px(720.0), px(1800.0)));
    bench.settle();

    let axis_x = bench.window.debug_bounds("axis X").unwrap();
    let axis_y = bench.window.debug_bounds("axis Y").unwrap();
    let ready = bench.window.debug_bounds("Step of X and Y, mm 10").unwrap();

    assert!(axis_x.top() > ready.bottom());
    assert!((f32::from(axis_x.size.height) - 36.0).abs() <= 0.5);
    assert!((f32::from(axis_y.top() - axis_x.bottom()) - 8.0).abs() <= 0.5);
}
