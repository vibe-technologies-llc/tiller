use std::time::{Duration, Instant};

use tiller_mobile::{Pressed, PrinterArea, PrinterConnection, ShownButton};

use crate::bench::{Bench, Kind, PATIENCE, Phone, ProbeKind};

fn press_with_yes(printer: &PrinterConnection, button: &ShownButton) {
    assert_eq!(button.refused, None, "{}", button.label);

    let mut agreed = None;

    loop {
        match printer.press(button.action.clone(), agreed).unwrap() {
            Pressed::Asks { question } => agreed = Some(question),
            pressed => break assert_eq!(pressed, Pressed::Sent),
        }
    }
}

fn home(bench: &Bench, phone: &Phone) {
    assert_eq!(phone.printer.send_typed("G28".to_owned()), Pressed::Sent);

    phone.sees_in_time(bench, "homed", |printer| {
        printer.movement().axes.iter().all(|axis| axis.is_homed)
    });
}

fn begin_manual_probe(bench: &Bench, phone: &Phone) {
    assert_eq!(
        phone.printer.send_typed("G1 Z5 F600".to_owned()),
        Pressed::Sent
    );

    bench.klipper_hears("G1 Z5 F600");

    assert_eq!(
        phone.printer.send_typed("MANUAL_PROBE".to_owned()),
        Pressed::Sent
    );

    phone.sees_in_time(bench, "manual probe active", |printer| {
        printer.by_hand().is_some()
    });
}

fn drain_areas(phone: &Phone) -> Vec<PrinterArea> {
    let mut areas = Vec::new();

    while let Ok(batch) = phone.heard.try_recv() {
        areas.extend(batch);
    }

    areas
}

fn heard_area(bench: &Bench, phone: &Phone, wanted: PrinterArea) -> bool {
    let end = Instant::now() + PATIENCE;

    while Instant::now() < end {
        if let Ok(batch) = phone.heard.recv_timeout(Duration::from_millis(20))
            && batch.contains(&wanted)
        {
            return true;
        }

        bench.klipper.advance(Duration::from_millis(250)).unwrap();
    }

    false
}

#[test]
fn idle_has_no_bar_and_manual_probe_shows_card_and_bar_words() {
    let bench = Bench::start();
    let phone = Phone::connected(&bench);
    let printer = &phone.printer;

    assert!(printer.by_hand().is_none());

    home(&bench, &phone);
    drain_areas(&phone);

    assert_eq!(printer.send_typed("G1 Z5 F600".to_owned()), Pressed::Sent);

    bench.klipper_hears("G1 Z5 F600");

    assert_eq!(printer.send_typed("MANUAL_PROBE".to_owned()), Pressed::Sent);

    assert!(heard_area(&bench, &phone, PrinterArea::ByHand));

    let shown = printer.by_hand().unwrap();

    assert_eq!(shown.title, "Manual Z probe");
    assert!(!shown.is_old);
    assert_eq!(shown.height, "5.000 mm");
    assert_eq!(shown.lower, "–");
    assert_eq!(shown.upper, "–");
    assert_eq!(shown.below_label, "Below");
    assert_eq!(shown.current_label, "Current Z");
    assert_eq!(shown.above_label, "Above");
    assert_eq!(shown.lower_label, "Lower (mm)");
    assert_eq!(shown.raise_label, "Raise (mm)");
    assert_eq!(shown.halfway_label, "Halfway");
    assert_eq!(shown.bar_summary, "Manual Z probe · 5.000 mm");
    assert_eq!(shown.bar_open, "Open bed mesh");
    assert_eq!(shown.point, None);
    assert_eq!(shown.shared_refusal, None);
    assert_eq!(shown.lower_steps.len(), 4);
    assert_eq!(shown.raise_steps.len(), 4);
    assert_ne!(shown.guide, "");
    assert_ne!(shown.after_accept, "");
    assert_ne!(shown.lower_steps[0].spoken, "");
    assert_ne!(shown.raise_steps[0].spoken, "");
    assert_ne!(shown.bisect_down.spoken, "");
    assert_ne!(shown.bisect_up.spoken, "");
    assert_ne!(shown.accept.spoken, "");
    assert_ne!(shown.abort.spoken, "");
}

#[test]
fn two_steps_pressed_quickly_arrive_in_order_and_halves_accept_and_abort_work() {
    let bench = Bench::start();
    let phone = Phone::connected(&bench);
    let printer = &phone.printer;

    home(&bench, &phone);
    begin_manual_probe(&bench, &phone);

    let shown = printer.by_hand().unwrap();
    let minus_one = shown.lower_steps[0].button.action.clone();
    let minus_tenth = shown.lower_steps[1].button.action.clone();

    assert_eq!(printer.press(minus_one, None).unwrap(), Pressed::Sent);
    assert_eq!(printer.press(minus_tenth, None).unwrap(), Pressed::Sent);

    phone.sees_in_time(&bench, "both steps applied", |printer| {
        printer
            .by_hand()
            .is_some_and(|hand| hand.height == "3.900 mm")
    });

    let scripts = bench.klipper.scripts();
    let first = scripts.iter().position(|line| line == "TESTZ Z=-1");
    let second = scripts.iter().position(|line| line == "TESTZ Z=-0.1");

    assert!(first < second, "{scripts:?}");

    let shown = printer.by_hand().unwrap();

    assert_eq!(shown.upper, "4.000 mm");
    assert_eq!(
        printer
            .press(shown.bisect_down.button.action, None)
            .unwrap(),
        Pressed::Sent
    );

    phone.sees_in_time(&bench, "halfway down", |printer| {
        printer
            .by_hand()
            .is_some_and(|hand| hand.height == "3.700 mm" && hand.upper == "3.900 mm")
    });

    let shown = printer.by_hand().unwrap();

    assert_eq!(
        printer.press(shown.bisect_up.button.action, None).unwrap(),
        Pressed::Sent
    );

    phone.sees_in_time(&bench, "halfway up", |printer| {
        printer.by_hand().is_some_and(|hand| {
            hand.height == "3.800 mm" && hand.lower == "3.700 mm" && hand.upper == "3.900 mm"
        })
    });

    let shown = printer.by_hand().unwrap();

    assert!(shown.bisect_down.spoken.contains("3.700 mm"));
    assert!(shown.bisect_up.spoken.contains("3.900 mm"));

    assert_eq!(
        printer.press(shown.accept.button.action, None).unwrap(),
        Pressed::Sent
    );

    phone.sees_in_time(&bench, "accepted and idle", |printer| {
        printer.by_hand().is_none()
    });

    assert_eq!(printer.send_typed("MANUAL_PROBE".to_owned()), Pressed::Sent);

    phone.sees_in_time(&bench, "second manual probe", |printer| {
        printer.by_hand().is_some()
    });

    let abort = printer.by_hand().unwrap().abort.button.action;

    assert_eq!(printer.press(abort, None).unwrap(), Pressed::Sent);

    phone.sees_in_time(&bench, "aborted and idle", |printer| {
        printer.by_hand().is_none()
    });
}

#[test]
fn a_mesh_without_a_probe_counts_points_and_keeps_the_card_between_points() {
    let bench = Bench::of(Kind {
        probe: ProbeKind::None,
        ..Kind::default()
    });
    let phone = Phone::connected(&bench);
    let printer = &phone.printer;

    home(&bench, &phone);
    printer.read_bed_mesh();
    phone.sees_in_time(&bench, "manual measure offered", |printer| {
        printer
            .bed_mesh(0, 10)
            .measure
            .first()
            .is_some_and(|way| way.button.refused.is_none())
    });

    let measure = printer.bed_mesh(0, 10).measure.remove(0).button;

    press_with_yes(printer, &measure);

    phone.sees_in_time(&bench, "first mesh point", |printer| {
        printer
            .by_hand()
            .and_then(|hand| hand.point)
            .is_some_and(|point| point.starts_with("Point 1 of "))
    });

    let first = printer.by_hand().unwrap();

    assert!(
        first.bar_summary.contains("Point 1 of "),
        "{}",
        first.bar_summary
    );
    assert_eq!(
        printer
            .press(first.lower_steps[0].button.action.clone(), None)
            .unwrap(),
        Pressed::Sent
    );

    phone.sees_in_time(&bench, "first point stepped", |printer| {
        printer
            .by_hand()
            .is_some_and(|hand| hand.height != first.height)
    });

    let stepped = printer.by_hand().unwrap();

    assert_eq!(
        printer.press(stepped.accept.button.action, None).unwrap(),
        Pressed::Sent
    );
    assert!(printer.by_hand().is_some());

    phone.sees_in_time(&bench, "second mesh point", |printer| {
        let Some(hand) = printer.by_hand() else {
            panic!("card disappeared between points");
        };

        hand.point
            .is_some_and(|point| point.starts_with("Point 2 of "))
    });

    let second = printer.by_hand().unwrap();

    assert!(
        second.bar_summary.contains("Point 2 of "),
        "{}",
        second.bar_summary
    );
    assert_eq!(
        printer.press(second.abort.button.action, None).unwrap(),
        Pressed::Sent
    );

    phone.sees_in_time(&bench, "mesh aborted", |printer| {
        printer.by_hand().is_none()
    });
}

#[test]
fn after_losing_the_link_nothing_pressed_is_sent_later() {
    let mut bench = Bench::start();

    let phone = Phone::connected(&bench);
    let printer = &phone.printer;

    home(&bench, &phone);
    begin_manual_probe(&bench, &phone);

    let minus_one = printer.by_hand().unwrap().lower_steps[0]
        .button
        .action
        .clone();

    bench.server_leaves();
    phone.sees_in_time(&bench, "old after disconnect", |printer| {
        printer.by_hand().is_some_and(|hand| hand.is_old)
    });

    let pressed = printer.press(minus_one, None).unwrap();

    assert!(matches!(pressed, Pressed::Refused { .. }), "{pressed:?}");

    let before = bench
        .klipper
        .scripts()
        .into_iter()
        .filter(|line| line.starts_with("TESTZ"))
        .count();

    bench.server_returns();
    phone.sees_in_time(&bench, "back online", |printer| {
        printer.by_hand().is_some_and(|hand| !hand.is_old)
    });

    bench.klipper.advance(Duration::from_secs(1)).unwrap();

    let after = bench
        .klipper
        .scripts()
        .into_iter()
        .filter(|line| line.starts_with("TESTZ"))
        .count();

    assert_eq!(before, after);
    assert_eq!(printer.by_hand().unwrap().height, "5.000 mm");
}
