use proptest::{prelude::*, sample::select};

use crate::{
    klipper::{Motion, Stroke},
    printer::{Call, Printer, Rect},
    render::{Rendered, render, render_park},
    soundness::{
        HOP, ROUNDING, Settings, assert_on_the_bed, assert_plain_numbers, assert_restored,
        in_gcode_terms, placed, plates, printers, reaches, settings, thorough,
    },
};

fn start_of_the_purge(motion: &Motion) -> [f64; 2] {
    let first = motion.deposits().next().unwrap();

    [first.from[0], first.from[1]]
}

fn assert_parked_where_the_purge_starts(
    printer: &Printer,
    settings: &Settings,
    call: &Call,
    parts: &[Rect],
) {
    let mut cold = printer.clone();

    cold.tools[0].can_extrude = false;

    let parked = render_park(&cold, call);
    let purged_at_once = render(printer, call);

    assert_eq!(parked.refusal, None);
    assert_eq!(parked.gcode.is_empty(), !purged_at_once.purged());
    assert_eq!(parked.gcode.is_empty(), parked.says("was not parked"));

    if parked.gcode.is_empty() {
        return;
    }

    assert_plain_numbers(&parked);

    let parking = Motion::run(&cold, &parked.gcode).unwrap();
    let floor = printer.gcode.base[2];
    let [x, y, z, _] = parking.state.position;

    let place = Rect::around([[x, y]]);

    assert_restored(&printer.gcode, &parking.state);
    assert_on_the_bed(printer, &place, settings.bed_margin);

    assert!(
        parking
            .strokes
            .iter()
            .all(|stroke| stroke.filament() == 0.0)
    );
    assert!((z - floor - settings.height - HOP).abs() < ROUNDING);

    for stroke in &parking.strokes {
        assert!(stroke.to[2] - floor >= settings.height + HOP - ROUNDING);
    }

    for part in parts {
        assert!(in_gcode_terms(place, printer).gap_to(part) >= settings.margin - ROUNDING);
    }

    let mut waited = printer.clone();

    waited.gcode = parking.state;

    let purge = Motion::run(&waited, &render(&waited, call).gcode).unwrap();
    let alone = Motion::run(printer, &purged_at_once.gcode).unwrap();
    let travelled: f64 = purge
        .strokes
        .iter()
        .take_while(|stroke| stroke.filament() == 0.0)
        .filter(|stroke| stroke.moves_sideways())
        .map(Stroke::travel)
        .sum();

    assert!(travelled < ROUNDING, "{travelled}");

    for (axis, start) in start_of_the_purge(&alone).into_iter().enumerate() {
        assert!((start - [x, y][axis]).abs() < ROUNDING);
    }
}

fn assert_refused(rendered: &Rendered, words: &str) {
    let refusal = rendered.refusal.as_deref().unwrap_or_default();

    assert!(refusal.starts_with("TILLER_PARK: "), "{rendered:?}");
    assert!(refusal.contains(words), "{rendered:?}");
    assert!(!rendered.purged());
}

proptest! {
    #![proptest_config(thorough())]

    #[test]
    fn the_nozzle_waits_where_a_purge_beside_labelled_parts_starts(
        printer in printers(),
        settings in settings(),
        shares in plates(),
        scale in select(vec![0.05, 0.3, 1.0]),
    ) {
        let parts = placed(&printer, &shares, scale);

        assert_parked_where_the_purge_starts(
            &printer.with_parts(&parts),
            &settings,
            &settings.call(),
            &parts,
        );
    }

    #[test]
    fn the_nozzle_waits_where_a_purge_beside_measured_bounds_starts(
        printer in printers(),
        settings in settings(),
        shares in plates(),
    ) {
        let part = placed(&printer, &shares[..1], 0.4)[0];
        let call = settings.call().measured("plates/benchy.gcode", part);

        assert_parked_where_the_purge_starts(&printer, &settings, &call, &[part]);
    }

    #[test]
    fn the_nozzle_waits_where_a_purge_beside_a_brim_no_label_knows_of_starts(
        printer in printers(),
        settings in settings(),
        shares in plates(),
        reaches in reaches(),
    ) {
        let parts = placed(&printer, &shares, 0.3);
        let brim = Rect::around(parts.iter().flat_map(Rect::corners)).grown(reaches);
        let call = settings.call().measured("plates/benchy.gcode", brim);

        assert_parked_where_the_purge_starts(
            &printer.with_parts(&parts),
            &settings,
            &call,
            &[brim],
        );
    }

    #[test]
    fn the_nozzle_waits_where_a_purge_without_a_known_part_starts(
        printer in printers(),
        settings in settings(),
    ) {
        assert_parked_where_the_purge_starts(&printer, &settings, &settings.call(), &[]);
    }
}

#[test]
fn a_high_nozzle_comes_down_only_once_it_is_beside_the_part() {
    let part = Rect::new([80.0, 80.0], [150.0, 150.0]);
    let mut printer = Printer::cartesian(235.0, 235.0).with_parts(&[part]);

    printer.gcode.position[2] = 60.0;

    let rendered = render_park(&printer, &Call::default());
    let motion = Motion::run(&printer, &rendered.gcode).unwrap();
    let [.., travel, descent] = motion.strokes.as_slice() else {
        panic!("too few moves");
    };

    assert!(rendered.says("TILLER_PARK: parking in front of the part"));
    assert!((travel.lowest() - 60.0).abs() < 0.001);
    assert!(!descent.moves_sideways());
    assert!((descent.to[2] - 2.8).abs() < 0.001);
}

#[test]
fn parking_unhomed_is_refused_in_words() {
    let mut printer = Printer::cartesian(235.0, 235.0);

    printer.homed_axes = "xy";

    assert_refused(&render_park(&printer, &Call::default()), "home all axes");
}

#[test]
fn a_wrong_setting_is_refused_as_the_purge_refuses_it() {
    let printer = Printer::cartesian(235.0, 235.0);

    let margin = render_park(&printer, &Call::with(&[("MARGIN", "wide")]));
    let style = render_park(&printer, &Call::with(&[("STYLE", "spiral")]));

    assert_refused(&margin, "MARGIN must be a number");
    assert_refused(&style, "STYLE must be line or blob");
}

#[test]
fn a_paused_print_is_not_parked_beside() {
    let printer = Printer::cartesian(235.0, 235.0);

    for paused in printer.paused_in_every_way() {
        assert_refused(&render_park(&paused, &Call::default()), "a print is paused");
    }

    let [by_macro, _] = printer.paused_in_every_way();

    assert_refused(&render_park(&by_macro, &Call::default()), "CLEAR_PAUSE");
}
