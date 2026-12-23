use tiller_config::PurgeSection;
use tiller_macros::PURGE;

use crate::{
    printer::{Call, Printer},
    render::render,
    section::MacroSection,
};

#[test]
fn the_macro_starts_out_with_the_defaults_of_the_configuration() {
    let section = MacroSection::read(PURGE);
    let configured = serde_json::to_value(PurgeSection::default()).unwrap();

    let mut variables = section.variables();

    variables.retain(|name, _| !name.starts_with("bounds_"));

    assert_eq!(serde_json::to_value(variables).unwrap(), configured);
}

#[test]
fn the_macro_takes_and_refuses_the_same_numbers_as_the_configuration() {
    let printer = Printer::cartesian(235.0, 235.0);
    let refusal =
        |key: &str, value: f64| render(&printer, &Call::default().set(key, value)).refusal;

    for number in PurgeSection::default().numbers() {
        let parameter = number
            .key
            .trim_end_matches("_mm")
            .trim_end_matches("_mm3_per_s")
            .to_uppercase();
        let words = format!(
            "TILLER_PURGE: {parameter} must be a number from {:.2} to {:.2}",
            number.least, number.most
        );

        assert_eq!(refusal(number.key, number.least), None);
        assert_eq!(refusal(number.key, number.most), None);
        assert_eq!(
            refusal(number.key, number.least - 0.001),
            Some(words.clone())
        );
        assert_eq!(refusal(number.key, number.most + 0.001), Some(words));
    }
}

#[test]
fn a_parameter_wins_over_every_variable() {
    let printer = Printer::cartesian(235.0, 235.0);
    let settings = [
        ("STYLE", "style", "blob", "blob".into()),
        ("LENGTH", "length_mm", "45", 45.0.into()),
        ("FLOW", "flow_mm3_per_s", "6.5", 6.5.into()),
        ("HEIGHT", "height_mm", "0.5", 0.5.into()),
        ("BED_MARGIN", "bed_margin_mm", "20", 20.0.into()),
        ("TIP_DISTANCE", "tip_distance_mm", "70", 70.0.into()),
        ("RETRACT", "retract_mm", "1.5", serde_json::Value::from(1.5)),
    ];

    let usual = render(&printer, &Call::default());

    for (parameter, variable, text, value) in settings {
        let asked = render(&printer, &Call::with(&[(parameter, text)]));
        let set = render(&printer, &Call::default().set(variable, value));
        let both = render(
            &printer,
            &Call::with(&[(parameter, text)]).set(variable, printer.gcode.speed),
        );

        assert_ne!(asked.gcode, usual.gcode, "{parameter}");
        assert_eq!(asked, set, "{parameter}");
        assert_eq!(asked, both, "{parameter}");
    }
}

#[test]
fn a_style_is_understood_in_capitals() {
    let printer = Printer::cartesian(235.0, 235.0);

    assert_eq!(
        render(&printer, &Call::with(&[("STYLE", "BLOB")])),
        render(&printer, &Call::with(&[("STYLE", "blob")]))
    );
}
