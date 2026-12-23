use crate::{
    printer::{Call, Printer, Rect},
    render::{Rendered, render},
};

fn assert_refused(rendered: &Rendered, words: &str) {
    let refusal = rendered.refusal.as_deref().unwrap_or_default();

    assert!(refusal.contains(words), "{rendered:?}");
    assert!(!rendered.purged());
}

#[test]
fn a_cold_nozzle_is_refused_in_words() {
    let mut printer = Printer::cartesian(235.0, 235.0);

    printer.tools[0].can_extrude = false;

    assert_refused(&render(&printer, &Call::default()), "too cold to extrude");
}

#[test]
fn a_printer_missing_one_homed_axis_is_refused_in_words() {
    for homed in ["", "xy", "xz", "yz"] {
        let mut printer = Printer::cartesian(235.0, 235.0);

        printer.homed_axes = homed;

        assert_refused(&render(&printer, &Call::default()), "home all axes");
    }
}

#[test]
fn a_paused_print_is_not_purged_beside() {
    let part = Rect::new([80.0, 80.0], [120.0, 120.0]);
    let printer = Printer::cartesian(235.0, 235.0).with_parts(&[part]);

    for paused in printer.paused_in_every_way() {
        assert_refused(
            &render(&paused, &Call::default()),
            "TILLER_PURGE: a print is paused",
        );
    }
}

#[test]
fn a_pause_that_outlived_its_print_is_refused_with_the_way_out() {
    let [by_macro, by_card] = Printer::cartesian(235.0, 235.0).paused_in_every_way();

    let left_over = render(&by_macro, &Call::default());
    let really_paused = render(&by_card, &Call::default());

    assert_refused(&left_over, "If none is, run CLEAR_PAUSE first");

    assert!(!really_paused.refusal.unwrap().contains("CLEAR_PAUSE"));
}

#[test]
fn a_printer_without_an_extruder_is_refused_in_words() {
    let mut printer = Printer::cartesian(235.0, 235.0);

    printer.active_tool = "";

    assert_refused(&render(&printer, &Call::default()), "no active extruder");
}

#[test]
fn a_setting_that_is_no_sensible_number_is_refused_by_name() {
    let printer = Printer::cartesian(235.0, 235.0);
    let parameters = [
        "LENGTH",
        "FLOW",
        "HEIGHT",
        "MARGIN",
        "BED_MARGIN",
        "TIP_DISTANCE",
        "RETRACT",
    ];

    for parameter in parameters {
        for value in [
            "nan", "-nan", "inf", "-inf", "1e400", "-1", "", "much", "1e9",
        ] {
            let rendered = render(&printer, &Call::with(&[(parameter, value)]));

            assert_refused(&rendered, &format!("{parameter} must be a number"));
        }
    }
}

#[test]
fn a_flow_length_or_height_of_nothing_is_refused() {
    let printer = Printer::cartesian(235.0, 235.0);

    for parameter in ["LENGTH", "FLOW", "HEIGHT"] {
        let rendered = render(&printer, &Call::with(&[(parameter, "0")]));

        assert_refused(&rendered, parameter);
    }
}

#[test]
fn an_unknown_style_is_refused() {
    let printer = Printer::cartesian(235.0, 235.0);

    assert_refused(
        &render(&printer, &Call::with(&[("STYLE", "spiral")])),
        "STYLE must be line or blob",
    );
}
