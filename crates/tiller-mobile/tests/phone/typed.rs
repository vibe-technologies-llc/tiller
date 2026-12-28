use serde_json::json;
use tiller_mobile::{
    Pressed, PrinterAction, PrinterConnection, PrinterControl, PrinterDegrees, ShownChosenStride,
    ShownDial, ShownNotice, StrideKind, TypedNumber, read_setting, typed_setting,
};

use crate::bench::{Bench, Kind, Phone};

const NOZZLE: &str = "extruder";

fn press(printer: &PrinterConnection, action: PrinterAction) -> Pressed {
    printer.press(action, None).unwrap()
}

fn chosen(printer: &PrinterConnection, kind: StrideKind, text: &str) -> ShownChosenStride {
    printer.chosen_stride(kind, text.to_owned())
}

fn speed(printer: &PrinterConnection) -> ShownDial {
    printer.movement().speed
}

fn flow(printer: &PrinterConnection) -> ShownDial {
    printer.movement().flow
}

fn ready_to_move_and_extrude(bench: &Bench, phone: &Phone) {
    let printer = &phone.printer;
    let heat = PrinterAction::Tune {
        control: PrinterControl::Target {
            id: NOZZLE.to_owned(),
            degrees: PrinterDegrees::Celsius,
        },
        value: 210.0,
    };

    assert_eq!(press(printer, heat), Pressed::Sent);
    assert_eq!(
        press(printer, printer.movement().home_all.action),
        Pressed::Sent
    );

    phone.sees_in_time(bench, "a homed printer with a hot nozzle", |printer| {
        let movement = printer.movement();

        movement.axes.iter().all(|axis| axis.is_homed)
            && movement.filament.all[0].forth.button.refused.is_none()
    });
}

fn a_printer_that_extrudes(longest: Option<f64>) -> (Bench, Phone) {
    let bench = Bench::of(Kind {
        longest_extrusion: longest,
        ..Kind::default()
    });
    let phone = Phone::connected(&bench);

    ready_to_move_and_extrude(&bench, &phone);

    (bench, phone)
}

#[test]
fn a_typed_step_length_and_speed_reach_klipper_as_they_were_typed() {
    let (bench, phone) = a_printer_that_extrudes(Some(200.0));
    let printer = &phone.printer;

    let offset = chosen(printer, StrideKind::ZOffset, "0,02");
    let across = chosen(printer, StrideKind::X, "7,5");
    let filament = chosen(printer, StrideKind::Filament, "120");
    let typed_speed = typed_setting(speed(printer), "87".to_owned()).unwrap();
    let typed_flow = typed_setting(flow(printer), "93,5".to_owned()).unwrap();

    assert_eq!(offset.problem, None);
    assert_eq!(offset.ready, None);
    assert_eq!(offset.stride.back.shown, "Closer");
    assert_eq!(across.stride.forth.shown, "+7.5");
    assert_eq!(filament.stride.forth.spoken, "Extrude 120 mm");
    assert_eq!(typed_speed.button.label, "Set speed");
    assert_eq!(typed_speed.problem, None);

    for button in [
        offset.stride.back.button,
        across.stride.forth.button,
        filament.stride.forth.button,
        typed_speed.button,
        typed_flow.button,
    ] {
        assert_eq!(button.refused, None);
        assert_eq!(press(printer, button.action), Pressed::Sent);
    }

    bench.klipper_hears("Z_ADJUST=-0.02");
    bench.klipper_hears("G1 X7.5");
    bench.klipper_hears("G1 E120");
    bench.klipper_hears("M220 S87");
    bench.klipper_hears("M221 S93.5");

    bench.until("the typed values in what Klipper reports", || {
        let moved = bench.reported("toolhead", "position");
        let gcode = |field| bench.reported("gcode_move", field);

        moved[0] == json!(7.5)
            && moved[3] == json!(120.0)
            && gcode("homing_origin")[2] == json!(-0.02)
            && gcode("speed_factor") == json!(0.87)
            && gcode("extrude_factor") == json!(0.935)
    });

    assert_eq!(printer.notices(), Vec::new());
}

#[test]
fn y_goes_the_typed_length_of_x_and_typing_alone_sends_nothing() {
    let (bench, phone) = a_printer_that_extrudes(None);
    let printer = &phone.printer;
    let before = bench.klipper.scripts();

    let across = chosen(printer, StrideKind::X, "7,5");
    let along = chosen(printer, StrideKind::Y, "7,5");

    assert_eq!(bench.klipper.scripts(), before);
    assert_eq!(across.stride.forth.spoken, "Move X by +7.5 mm");
    assert_eq!(along.stride.back.spoken, "Move Y by -7.5 mm");

    assert_eq!(
        press(printer, along.stride.forth.button.action),
        Pressed::Sent
    );

    bench.klipper_hears("G1 Y7.5");
}

#[test]
fn a_typed_z_length_is_moved_and_a_corrected_text_is_refused_no_more() {
    let (bench, phone) = a_printer_that_extrudes(None);
    let printer = &phone.printer;

    let wrong = chosen(printer, StrideKind::Z, "2,5x");
    let corrected = chosen(printer, StrideKind::Z, "2,5");

    assert_eq!(wrong.problem.as_deref(), Some("Not a number"));
    assert_eq!(corrected.problem, None);
    assert_eq!(corrected.stride.forth.button.refused, None);

    assert_eq!(
        press(printer, corrected.stride.forth.button.action),
        Pressed::Sent
    );

    bench.until("Z at the typed height", || {
        bench.reported("toolhead", "position")[2] == json!(2.5)
    });
}

#[test]
fn a_typed_speed_is_kept_to_a_tenth_of_a_percent() {
    let bench = Bench::start();
    let phone = Phone::connected(&bench);

    let typed = typed_setting(speed(&phone.printer), "87,26".to_owned()).unwrap();

    assert_eq!(
        typed.button.action,
        PrinterAction::Tune {
            control: PrinterControl::Speed,
            value: 87.3
        }
    );
}

#[test]
fn a_typed_ready_size_is_that_ready_one() {
    let bench = Bench::start();
    let phone = Phone::connected(&bench);

    let typed = chosen(&phone.printer, StrideKind::X, "10.0");

    assert_eq!(typed.ready, Some(2));
    assert_eq!(typed.problem, None);
    assert_eq!(typed.stride.shown, "10");
}

#[test]
fn what_is_no_number_or_beyond_a_limit_is_told_and_holds_both_buttons() {
    let (bench, phone) = a_printer_that_extrudes(None);
    let printer = &phone.printer;
    let before = bench.klipper.scripts();

    for (kind, text, words) in [
        (StrideKind::X, "ten", "Not a number"),
        (StrideKind::X, "", "Not a number"),
        (StrideKind::Y, "900", "At most 235 mm"),
        (StrideKind::Z, "0", "At least 0.001 mm"),
        (StrideKind::ZOffset, "1,5", "At most 1 mm"),
        (StrideKind::Filament, "120", "At most 50 mm"),
    ] {
        let typed = chosen(printer, kind, text);

        assert_eq!(typed.problem.as_deref(), Some(words), "{kind:?} {text:?}");
        assert_eq!(typed.ready, None);

        for step in [typed.stride.back, typed.stride.forth] {
            assert_eq!(step.button.refused.as_deref(), Some(words));
            assert_eq!(
                press(printer, step.button.action),
                Pressed::Refused {
                    reason: words.to_owned()
                }
            );
        }
    }

    assert_eq!(bench.klipper.scripts(), before);

    let told: Vec<ShownNotice> = printer.notices();

    assert!(
        told.iter()
            .any(|notice| notice.title == "Extrude was not sent" && notice.words == "At most 50 mm"),
        "{told:?}"
    );
}

#[test]
fn a_typed_speed_or_flow_that_does_not_fit_is_told_and_sends_nothing() {
    let bench = Bench::start();
    let phone = Phone::connected(&bench);
    let printer = &phone.printer;
    let before = bench.klipper.scripts();

    for (text, words) in [("fast", "Not a number"), ("500", "At most 200")] {
        let typed = typed_setting(speed(printer), text.to_owned()).unwrap();

        assert_eq!(typed.problem.as_deref(), Some(words));
        assert_eq!(typed.button.refused.as_deref(), Some(words));
        assert_eq!(
            press(printer, typed.button.action),
            Pressed::Refused {
                reason: words.to_owned()
            }
        );
    }

    assert_eq!(
        read_setting(flow(printer), "0".to_owned()).unwrap(),
        TypedNumber::Misfit {
            words: "At least 1".to_owned()
        }
    );
    assert_eq!(bench.klipper.scripts(), before);
}
