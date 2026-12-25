use tiller_mobile::{
    Pressed, PrinterAction, PrinterConnection, PrinterControl, PrinterDegrees, ShownDial,
    ShownHeater, TypedNumber, read_setting,
};

use crate::bench::{Bench, Phone};

const BED: &str = "heater_bed";

fn bed(printer: &PrinterConnection) -> ShownHeater {
    printer
        .temperatures()
        .heaters
        .into_iter()
        .find(|heater| heater.id == BED)
        .unwrap()
}

fn bed_dial(printer: &PrinterConnection) -> ShownDial {
    bed(printer).dial.unwrap()
}

fn connected() -> (Bench, Phone) {
    let bench = Bench::start();
    let phone = Phone::connected(&bench);

    phone.printer.read_settings();
    phone.hears("the settings", |printer| {
        printer.settings().refused.is_none() && !printer.settings().units.is_empty()
    });
    phone.hears("the limits of the bed", |printer| {
        bed(printer).dial.is_some()
    });

    (bench, phone)
}

fn measure_in(phone: &Phone, choice: usize, sign: &str) {
    let button = phone.printer.settings().units[0].choices[choice]
        .choose
        .action
        .clone();

    assert_eq!(phone.printer.press(button, None).unwrap(), Pressed::Sent);

    phone.hears("the other unit", |printer| {
        bed_dial(printer).scale.unit == sign
    });
}

fn set(phone: &Phone, control: PrinterControl, value: f64) -> Pressed {
    phone
        .printer
        .press(PrinterAction::Tune { control, value }, None)
        .unwrap()
}

fn typed(phone: &Phone, text: &str) -> Pressed {
    let dial = bed_dial(&phone.printer);
    let TypedNumber::Fits { value } = read_setting(dial.clone(), text.to_owned()).unwrap() else {
        panic!("{text} does not fit");
    };

    set(phone, dial.control, value)
}

fn heats_to(bench: &Bench, phone: &Phone, celsius: f64, shown: &str) {
    phone.sees_in_time(bench, shown, |printer| {
        bed(printer).target == shown
            && (bench.reported(BED, "target").as_f64().unwrap() - celsius).abs() < 1e-9
    });
}

#[test]
fn a_target_typed_in_fahrenheit_reaches_klipper_in_celsius_and_nought_is_off() {
    let (bench, phone) = connected();
    let printer = &phone.printer;

    measure_in(&phone, 1, "°F");

    let dial = bed_dial(printer);

    assert_eq!((dial.scale.lowest, dial.value), (32.0, 0.0));
    assert!(bed(printer).temperature.ends_with(" °F"));
    assert_eq!(bed(printer).target, "off");
    assert_eq!(
        read_setting(dial, "5".to_owned()).unwrap(),
        TypedNumber::Misfit {
            words: "At least 32".to_owned()
        }
    );

    assert_eq!(typed(&phone, "140"), Pressed::Sent);

    heats_to(&bench, &phone, 60.0, "140 °F");

    assert_eq!(bed_dial(printer).shown, "140 °F");

    assert_eq!(typed(&phone, "0"), Pressed::Sent);

    heats_to(&bench, &phone, 0.0, "off");

    assert_eq!(typed(&phone, "140"), Pressed::Sent);

    heats_to(&bench, &phone, 60.0, "140 °F");

    assert_eq!(typed(&phone, "32"), Pressed::Sent);

    heats_to(&bench, &phone, 0.0, "off");
}

#[test]
fn the_highest_of_a_fahrenheit_scale_is_within_the_limit_of_the_heater() {
    let (bench, phone) = connected();
    let printer = &phone.printer;
    let limit = bed_dial(printer).scale.highest;

    measure_in(&phone, 1, "°F");

    let dial = bed_dial(printer);

    assert!(matches!(
        set(&phone, dial.control.clone(), dial.scale.highest + 1.0),
        Pressed::Refused { .. }
    ));
    assert_eq!(set(&phone, dial.control, dial.scale.highest), Pressed::Sent);

    phone.sees_in_time(&bench, "the bed at its highest", |_| {
        let target = bench.reported(BED, "target").as_f64().unwrap();

        target <= limit && target > limit - 1.0
    });
}

#[test]
fn a_number_keeps_the_unit_it_was_shown_in_when_the_setting_changes_under_it() {
    let (bench, phone) = connected();
    let printer = &phone.printer;

    measure_in(&phone, 1, "°F");

    let shown_in_fahrenheit = bed_dial(printer).control;

    assert_eq!(
        shown_in_fahrenheit,
        PrinterControl::Target {
            id: BED.to_owned(),
            degrees: PrinterDegrees::Fahrenheit
        }
    );

    measure_in(&phone, 0, "°C");

    assert_eq!(set(&phone, shown_in_fahrenheit, 140.0), Pressed::Sent);

    heats_to(&bench, &phone, 60.0, "60 °C");

    measure_in(&phone, 1, "°F");

    assert_eq!(bed(printer).target, "140 °F");
    assert_eq!(bed_dial(printer).value, 140.0);
}

#[test]
fn a_light_is_coloured_channel_by_channel_and_keeps_what_was_asked_before() {
    let bench = Bench::start();
    let phone = Phone::connected(&bench);
    let printer = &phone.printer;

    phone.hears("the light", |printer| !printer.outputs().lights.is_empty());

    let light = printer.outputs().lights.remove(0);
    let channels = |printer: &PrinterConnection| -> Vec<f64> {
        let light = printer.outputs().lights.remove(0);

        light.channels.iter().map(|channel| channel.value).collect()
    };

    assert_eq!(light.colours_label, "Colour");
    assert_eq!(light.uneven, None);
    assert_eq!(light.leds, vec![None; 3]);

    for (channel, percent) in [(0, 100.0), (1, 50.0)] {
        let action = printer
            .light_with(light.id.clone(), light.channels[channel].channel, percent)
            .unwrap()
            .unwrap();

        assert_eq!(printer.press(action, None).unwrap(), Pressed::Sent);
    }

    assert_eq!(channels(printer)[..2], [100.0, 50.0]);

    phone.sees_in_time(&bench, "the colour on every LED", |printer| {
        printer.outputs().lights[0].leds == vec![Some("#ff8000".to_owned()); 3]
    });

    assert_eq!(
        printer
            .light_with("led nothing".to_owned(), light.channels[0].channel, 1.0)
            .unwrap(),
        None
    );
}
