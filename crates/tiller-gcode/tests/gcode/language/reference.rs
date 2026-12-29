use std::collections::BTreeSet;

use tiller_gcode::language::{LineState, Meaning};

use super::REFERENCE;

const DOCUMENTED: &str = include_str!("documented.txt");

const WRITTEN_FOR_OTHER_FIRMWARES: [&str; 16] = [
    "G20", "G29", "G5", "M42", "M80", "M81", "M92", "M201", "M203", "M205", "M300", "M420", "M500",
    "M600", "M851", "M900",
];

#[test]
fn everything_klippers_reference_names_is_in_ours_with_its_parameters() {
    for line in DOCUMENTED.lines() {
        let mut names = line.split(' ');

        let name = names.next().unwrap();

        let known = REFERENCE
            .known(name)
            .unwrap_or_else(|| panic!("{name} is missing"));

        assert!(known.is_taken_by_klipper(), "{name}");

        for parameter in names {
            assert!(known.parameter(parameter).is_some(), "{name} {parameter}");
        }
    }
}

#[test]
fn names_are_unique_sorted_and_found_again() {
    let names: Vec<_> = REFERENCE.instructions().map(|known| known.name).collect();
    let once: BTreeSet<_> = names.iter().collect();

    let place = |name: &str| names.iter().position(|known| *known == name).unwrap();

    assert_eq!(once.len(), names.len());
    assert!(place("G2") < place("G10") && place("G92") < place("M18"));
    assert!(place("M900") < place("SAVE_CONFIG") && place("PAUSE") < place("RESUME"));

    for name in names {
        assert_eq!(REFERENCE.known(name).unwrap().name, name);
        assert_eq!(REFERENCE.known(&name.to_lowercase()).unwrap().name, name);
    }
}

#[test]
fn everything_is_described() {
    let is_a_sentence = |text: &str| {
        !text.is_empty() && text.trim() == text && !text.ends_with('.') && !text.contains("  ")
    };

    for known in REFERENCE.instructions() {
        let name = known.name;

        assert!(is_a_sentence(known.summary), "{name}");
        assert_eq!(
            known.instead.is_empty(),
            known.is_taken_by_klipper(),
            "{name}"
        );

        let mut parameters = BTreeSet::new();

        for parameter in known.parameters() {
            assert!(
                is_a_sentence(parameter.meaning),
                "{name} {}",
                parameter.name
            );
            assert!(
                parameters.insert(parameter.name),
                "{name} {}",
                parameter.name
            );
        }
    }
}

#[test]
fn every_example_is_explained_without_anything_unknown() {
    for known in REFERENCE
        .instructions()
        .filter(|known| known.is_taken_by_klipper())
    {
        let example = known.example;
        let line = example.as_bytes();

        let whole = REFERENCE.explain(line, LineState::FILE, 0).unwrap();
        let (spans, _) = REFERENCE.colour(line, LineState::FILE);

        assert_eq!(
            REFERENCE.known(&whole.title).unwrap().name,
            known.name,
            "{example}"
        );
        assert_eq!(whole.trouble, None, "{example}");
        assert!(
            whole.parameters.iter().all(|parameter| parameter.is_known),
            "{example}"
        );
        assert!(
            spans.iter().all(|span| span.meaning != Meaning::Refused),
            "{example}"
        );

        for span in spans.iter().filter(|span| span.meaning != Meaning::Blank) {
            let here = REFERENCE
                .explain(line, LineState::FILE, span.range.start)
                .unwrap();

            assert!(here.is_known, "{example} {span:?}");
            assert_eq!(here.trouble, None, "{example} {span:?}");
        }
    }
}

#[test]
fn what_others_write_is_listed_with_what_to_use_instead() {
    for name in WRITTEN_FOR_OTHER_FIRMWARES {
        let known = REFERENCE.known(name).unwrap_or_else(|| panic!("{name}"));

        assert!(!known.is_taken_by_klipper(), "{name}");
        assert!(!known.instead.is_empty(), "{name}");
    }
}

#[test]
fn a_tool_is_known_by_any_number_a_printer_may_have() {
    assert_eq!(REFERENCE.known("T0").unwrap().name, "T");
    assert_eq!(REFERENCE.known("t12").unwrap().name, "T");
    assert_eq!(REFERENCE.known("T1000"), None);
}

#[test]
fn cartographer_and_scanner_commands_are_explained_with_their_sections() {
    let modern = REFERENCE
        .explain(b"CARTOGRAPHER_TOUCH_HOME", LineState::FILE, 0)
        .unwrap();
    let legacy = REFERENCE
        .explain(b"PROBE_SWITCH MODE=scan", LineState::FILE, 0)
        .unwrap();
    let shared = REFERENCE
        .explain(b"CARTOGRAPHER_QUERY FIELD=all", LineState::FILE, 0)
        .unwrap();

    assert!(modern.is_known);
    assert_eq!(modern.needs.as_deref(), Some("[cartographer]"));
    assert!(legacy.is_known);
    assert_eq!(legacy.needs.as_deref(), Some("[scanner]"));
    assert!(shared.is_known);
    assert_eq!(shared.needs.as_deref(), Some("[cartographer] or [scanner]"));
}
