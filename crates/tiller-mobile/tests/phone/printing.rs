use tiller_mobile::{
    Pressed, PrinterAction, PrinterArea, PrinterConnection, PrinterControl, PrinterDegrees,
    ShownPrint, ShownQuestion, ShownTone,
};

use crate::bench::{Bench, Phone};

const BED: &str = "heater_bed";
const FILE: &str = "bracket.gcode";
const NOT_CONNECTED: &str = "Not connected to the printer";

fn a_long_print() -> String {
    let back_and_forth = "G1 X200 E1 F300\nG1 X0 E1\n".repeat(40);

    format!("G28\nM109 S200\nM83\n{back_and_forth}")
}

fn bed_to(celsius: f64) -> PrinterAction {
    PrinterAction::Tune {
        control: PrinterControl::Target {
            id: BED.to_owned(),
            degrees: PrinterDegrees::Celsius,
        },
        value: celsius,
    }
}

fn refused(reason: &str) -> Pressed {
    Pressed::Refused {
        reason: reason.to_owned(),
    }
}

fn press(printer: &PrinterConnection, action: PrinterAction) -> Pressed {
    printer.press(action, None).unwrap()
}

fn state(printer: &PrinterConnection) -> Option<String> {
    printer.print().map(|print| print.state)
}

fn press_first_button(printer: &PrinterConnection, label: &str) {
    let ShownPrint { buttons, .. } = printer.print().unwrap();

    assert_eq!(buttons[0].label, label);
    assert_eq!(buttons[0].refused, None);
    assert_eq!(press(printer, buttons[0].action.clone()), Pressed::Sent);
}

fn bed_target(printer: &PrinterConnection) -> String {
    let temperatures = printer.temperatures();

    temperatures
        .heaters
        .into_iter()
        .find(|heater| heater.id == BED)
        .unwrap()
        .target
}

fn asks(printer: &PrinterConnection, action: PrinterAction) -> ShownQuestion {
    match press(printer, action) {
        Pressed::Asks { question } => question,
        other => panic!("a question was expected, not {other:?}"),
    }
}

fn a_labelled_print() -> String {
    let moves = "G1 X200 E1 F300\nG1 X0 E1\n".repeat(25);

    format!(
        "EXCLUDE_OBJECT_DEFINE NAME=bracket_left CENTER=50,50 POLYGON=[[40,40],[60,40],[60,60],[40,60]]\n\
         EXCLUDE_OBJECT_DEFINE NAME=bracket_right CENTER=150,50 POLYGON=[[140,40],[160,40],[160,60],[140,60]]\n\
         G28\nM109 S200\nM83\n\
         EXCLUDE_OBJECT_START NAME=bracket_left\n{moves}EXCLUDE_OBJECT_END NAME=bracket_left\n\
         EXCLUDE_OBJECT_START NAME=bracket_right\n{moves}EXCLUDE_OBJECT_END NAME=bracket_right\n"
    )
}

fn starts_to_print(bench: &Bench, phone: &Phone) {
    let start = PrinterAction::Start {
        file: FILE.to_owned(),
    };

    let mut question = asks(&phone.printer, start.clone());

    assert_eq!(question.title, "Print bracket.gcode?");

    while let Pressed::Asks { question: anew } =
        phone.printer.press(start.clone(), Some(question)).unwrap()
    {
        question = anew;
    }

    phone.sees_in_time(bench, "a print", |printer| {
        state(printer).as_deref() == Some("Printing")
    });
}

fn the_server_goes_away_and_nothing_is_sent_again(bench: &mut Bench, phone: &Phone) {
    let printer = &phone.printer;
    let sent_before = bench.klipper.scripts();

    bench.server_leaves();
    phone.hears("the server leaving", |printer| {
        printer
            .standing()
            .banner
            .is_some_and(|banner| banner.try_now.is_some())
    });

    let away = printer.standing();

    assert!(away.is_old);
    assert_eq!(away.emergency_stop.refused.as_deref(), Some(NOT_CONNECTED));
    assert_eq!(
        away.banner.unwrap().headline,
        "No connection to Shed".to_owned()
    );
    assert_eq!(printer.print().unwrap().name, FILE);
    assert_eq!(press(printer, bed_to(100.0)), refused(NOT_CONNECTED));
    assert_eq!(printer.emergency_stop(), refused(NOT_CONNECTED));
    assert_eq!(printer.send_typed("G28".to_owned()), refused(NOT_CONNECTED));

    bench.server_returns();
    printer.check_now();
    phone.hears("the server coming back", |printer| {
        let standing = printer.standing();

        standing.headline == "Printing" && !standing.is_old
    });
    phone.sees_in_time(bench, "the print going on by itself", |printer| {
        printer.print().is_some_and(|print| print.fraction > 0.1)
    });

    assert_eq!(bench.klipper.scripts(), sent_before);
    assert_eq!(bench.reported(BED, "target"), 60.0);
}

#[test]
fn a_print_is_run_from_the_phone_alone() {
    let mut bench = Bench::start();

    bench.write_gcode(FILE, &a_long_print());

    let phone = Phone::connected(&bench);
    let printer = &phone.printer;

    assert_eq!(printer.print(), None);
    assert_eq!(printer.standing().banner, None);

    starts_to_print(&bench, &phone);
    phone.sees_in_time(&bench, "progress", |printer| {
        printer.print().is_some_and(|print| print.fraction > 0.02)
    });

    let print = printer.print().unwrap();

    assert_eq!(print.name, FILE);
    assert_eq!(print.tone, ShownTone::Good);
    assert_ne!(print.progress, "0.0 %");
    assert!(print.time_left.is_some_and(|left| left != "–"));
    assert!(printer.standing().title.ends_with("% · Printing · Shed"));

    assert_eq!(
        press(printer, PrinterAction::HomeAll),
        refused("Not during a print")
    );

    phone.hears("the refusal", |printer| {
        printer.notices().iter().any(|notice| {
            notice.title == "Home all is not possible now" && notice.words == "Not during a print"
        })
    });

    press_first_button(printer, "Pause");
    phone.sees_in_time(&bench, "the pause", |printer| {
        state(printer).as_deref() == Some("Paused")
    });

    press_first_button(printer, "Resume");
    phone.sees_in_time(&bench, "the print going on", |printer| {
        state(printer).as_deref() == Some("Printing")
    });

    assert_eq!(press(printer, bed_to(60.0)), Pressed::Sent);
    assert_eq!(bed_target(printer), "60 °C");

    bench.klipper_hears("SET_HEATER_TEMPERATURE HEATER=heater_bed TARGET=60");
    phone.sees_in_time(&bench, "a warmer bed", |printer| {
        printer.temperatures().heaters.iter().any(|heater| {
            heater.id == BED && heater.is_on && heater.dial.as_ref().unwrap().shown == "60 °C"
        })
    });

    assert_eq!(press(printer, bed_to(500.0)), refused("At most 120 °C"));

    let question = asks(printer, PrinterAction::Cancel);
    let about_another_file = ShownQuestion {
        title: "Cancel benchy.gcode?".to_owned(),
        ..question.clone()
    };
    let asked_again = printer
        .press(PrinterAction::Cancel, Some(about_another_file))
        .unwrap();

    assert_eq!(question.title, "Cancel bracket.gcode?");
    assert_eq!(asked_again, Pressed::Asks { question });
    assert_eq!(state(printer).as_deref(), Some("Printing"));

    the_server_goes_away_and_nothing_is_sent_again(&mut bench, &phone);

    assert_eq!(printer.emergency_stop(), Pressed::Sent);

    bench.klipper_is_stopped();
    phone.sees_in_time(&bench, "the stop in Klipper's words", |printer| {
        let standing = printer.standing();

        standing.headline == "Klipper has shut down"
            && standing
                .banner
                .is_some_and(|banner| banner.klippers_words.is_some())
    });

    let banner = printer.standing().banner.unwrap();
    let remedies: Vec<_> = banner
        .remedies
        .iter()
        .map(|remedy| (remedy.label.as_str(), remedy.refused.as_deref()))
        .collect();

    assert_eq!(banner.tone, ShownTone::Danger);
    assert_eq!(
        remedies,
        [("Restart firmware", None), ("Restart Klipper", None)]
    );
    assert_eq!(
        press(printer, PrinterAction::HomeAll),
        refused("Klipper has shut down. Restart it first")
    );
}

#[test]
fn a_question_that_was_answered_is_carried_out() {
    let bench = Bench::start();

    bench.write_gcode(FILE, &a_long_print());

    let phone = Phone::connected(&bench);
    let printer = &phone.printer;

    starts_to_print(&bench, &phone);

    let question = asks(printer, PrinterAction::Cancel);
    let offered = printer.offer(PrinterAction::Cancel).unwrap();

    assert_eq!(offered.question.as_ref(), Some(&question));
    assert_eq!(
        printer
            .press(PrinterAction::Cancel, Some(question))
            .unwrap(),
        Pressed::Sent
    );

    phone.sees_in_time(&bench, "the end", |printer| printer.print().is_none());

    assert_eq!(printer.standing().headline, "Cancelled");
}

#[test]
fn what_klipper_refuses_is_told_in_its_own_words() {
    let bench = Bench::start();
    let phone = Phone::connected(&bench);
    let printer = &phone.printer;

    assert_eq!(printer.send_typed("G1 X10".to_owned()), Pressed::Sent);

    phone.hears_of(PrinterArea::Notices);

    let notice = printer.notices().remove(0);
    let console = printer.console(100);
    let typed: Vec<_> = console
        .lines
        .iter()
        .map(|line| line.text.as_str())
        .collect();

    assert_eq!(notice.title, "G1 X10 was refused");
    assert!(notice.words.contains("Must home axis first"));
    assert!(typed.contains(&"G1 X10"));
    assert_eq!(printer.console(1).lines.len(), 1);

    printer.dismiss(notice.id);
    phone.hears_of(PrinterArea::Notices);

    assert_eq!(printer.notices(), []);
}

#[test]
fn a_typed_m112_is_the_emergency_stop() {
    let bench = Bench::start();
    let phone = Phone::connected(&bench);

    assert_eq!(phone.printer.send_typed("m112".to_owned()), Pressed::Sent);

    bench.klipper_is_stopped();
    phone.sees_in_time(&bench, "the stop", |printer| {
        printer.standing().headline == "Klipper has shut down"
    });

    assert_eq!(bench.klipper.scripts(), [""; 0]);
}

#[test]
fn everything_that_can_be_moved_or_switched_is_shown_with_a_name_and_a_button() {
    let bench = Bench::start();
    let phone = Phone::connected(&bench);
    let printer = &phone.printer;

    let movement = printer.movement();
    let [x, ..] = &movement.axes[..] else {
        panic!("no axes");
    };

    assert_eq!(x.position, "–");
    assert_eq!(x.steps[0].button.refused.as_deref(), Some("Home X first"));
    assert_eq!(movement.speed.shown, "100 %");
    assert_eq!(movement.home_all.refused, None);
    assert!(
        movement.extrude[0]
            .button
            .refused
            .as_deref()
            .unwrap()
            .contains("colder")
    );

    assert_eq!(press(printer, movement.home_all.action), Pressed::Sent);

    phone.sees_in_time(&bench, "a homed printer", |printer| {
        printer.movement().axes.iter().all(|axis| axis.is_homed)
    });

    assert_eq!(printer.movement().axes[0].position, "0.00");

    let outputs = printer.outputs();
    let fan = outputs.fans.iter().find(|fan| fan.id == "fan").unwrap();
    let hotend = outputs
        .fans
        .iter()
        .find(|fan| fan.id == "heater_fan hotend_fan")
        .unwrap();
    let pin = &outputs.pins[0];

    assert_eq!(fan.name, "Part fan");
    assert_eq!(fan.dial.refused, None);
    assert_eq!(
        hotend.dial.refused.as_deref(),
        Some("Klipper controls this by itself")
    );
    assert!(!pin.is_on);

    let half = PrinterAction::Tune {
        control: fan.dial.control.clone(),
        value: 50.0,
    };

    assert_eq!(press(printer, half), Pressed::Sent);
    assert_eq!(press(printer, pin.switch.action.clone()), Pressed::Sent);
    assert_eq!(
        press(printer, outputs.lights[0].switch.action.clone()),
        Pressed::Sent
    );

    phone.sees_in_time(&bench, "all of them on", |printer| {
        let outputs = printer.outputs();

        outputs.fans[0].dial.shown == "50 %" && outputs.pins[0].is_on && outputs.lights[0].is_on
    });
    phone.sees_in_time(&bench, "no button waiting", |printer| {
        !printer.outputs().pins[0].switch.is_waiting
    });

    assert_eq!(bench.reported("fan", "speed"), 0.5);
}

#[test]
fn a_labelled_print_lists_its_parts_and_leaves_one_out_after_the_yes() {
    let bench = Bench::start();

    bench.write_gcode(FILE, &a_labelled_print());

    let phone = Phone::connected(&bench);
    let printer = &phone.printer;

    starts_to_print(&bench, &phone);
    phone.sees_in_time(&bench, "the labelled parts", |printer| {
        printer
            .job()
            .job
            .and_then(|job| job.parts)
            .is_some_and(|parts| parts.rows.first().is_some_and(|row| row.is_current))
    });

    let parts = printer.job().job.unwrap().parts.unwrap();
    let [first, second] = &parts.rows[..] else {
        panic!("expected two parts, got {:?}", parts.rows);
    };

    assert_eq!(parts.heading, "Parts");
    assert_eq!(parts.summary, "2 parts");
    assert_eq!(first.name, "BRACKET_LEFT");
    assert!(first.is_current);
    assert!(!first.is_left_out);
    assert_eq!(first.state.as_deref(), Some("Printing now"));
    assert_eq!(first.leave_out.label, "Leave out");
    assert_eq!(first.spoken, "Leave out BRACKET_LEFT");
    assert_eq!(
        first.leave_out.action,
        PrinterAction::LeaveOut {
            part: "BRACKET_LEFT".to_owned(),
        }
    );
    assert_eq!(second.name, "BRACKET_RIGHT");
    assert!(!second.is_current);
    assert!(!second.is_left_out);
    assert_eq!(second.state, None);
    assert_eq!(second.spoken, "Leave out BRACKET_RIGHT");

    let leave_out = second.leave_out.action.clone();
    let question = asks(printer, leave_out.clone());

    assert_eq!(question.title, "Leave out BRACKET_RIGHT?");
    assert!(
        !bench
            .klipper
            .scripts()
            .iter()
            .any(|script| script.contains("EXCLUDE_OBJECT"))
    );
    assert_eq!(
        printer.press(leave_out, Some(question)).unwrap(),
        Pressed::Sent
    );

    bench.klipper_hears("EXCLUDE_OBJECT NAME=BRACKET_RIGHT");
    phone.sees_in_time(&bench, "the part left out", |printer| {
        printer
            .job()
            .job
            .and_then(|job| job.parts)
            .is_some_and(|parts| {
                parts
                    .rows
                    .iter()
                    .any(|row| row.name == "BRACKET_RIGHT" && row.is_left_out)
            })
    });

    let updated = printer.job().job.unwrap().parts.unwrap();

    assert_eq!(updated.summary, "2 parts, 1 left out");
    assert!(updated.rows[1].is_left_out);
    assert_eq!(updated.rows[1].state.as_deref(), Some("Left out"));
}

#[test]
fn a_print_without_labels_has_no_parts() {
    let bench = Bench::start();

    bench.write_gcode(FILE, &a_long_print());

    let phone = Phone::connected(&bench);
    let printer = &phone.printer;

    starts_to_print(&bench, &phone);
    phone.sees_in_time(&bench, "progress without labels", |printer| {
        printer.job().job.is_some_and(|job| job.fraction > 0.02)
    });

    assert_eq!(printer.job().job.unwrap().parts, None);
}
