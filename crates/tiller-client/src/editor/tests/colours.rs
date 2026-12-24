use tiller_gcode::language::{LineState, OwnInstruction, Reference};
use tiller_theme::BUILT_IN;

use crate::editor::ink::{CodeInk, inked};

#[test]
fn every_ink_names_the_variable_a_theme_writes_for_its_colour() {
    for built_in in BUILT_IN {
        let theme = built_in.theme();
        let css = theme.css_variables();

        for ink in CodeInk::ALL {
            let colour = theme.palette.colour(ink.token());
            let written = format!(";{}:{colour};", ink.css_variable());

            assert!(css.contains(&written), "{ink:?}");
        }
    }
}

#[test]
fn every_ink_has_its_own_place_among_all() {
    for (place, ink) in CodeInk::ALL.into_iter().enumerate() {
        assert_eq!(ink as usize, place);
    }
}

#[test]
fn the_samples_are_coloured_as_the_editor_colours_them() {
    let reference = Reference::new([OwnInstruction::new("LOAD_FILAMENT", None)]);

    for sample in CodeInk::SAMPLES {
        let line: String = sample.iter().map(|(_, words)| *words).collect();
        let before = if line.starts_with('{') {
            LineState::MACRO
        } else {
            LineState::FILE
        };

        let spans = inked(reference.colour(line.as_bytes(), before).0);

        let drawn: Vec<_> = spans
            .into_iter()
            .map(|span| (span.ink, line[span.range].to_owned()))
            .collect();
        let expected: Vec<_> = sample
            .iter()
            .map(|(ink, words)| (*ink, (*words).to_owned()))
            .collect();

        assert_eq!(drawn, expected);
    }
}

#[test]
fn the_samples_show_every_ink_but_that_of_a_refusal() {
    let shown = |ink| {
        CodeInk::SAMPLES
            .into_iter()
            .flatten()
            .any(|(shown, _)| *shown == ink)
    };
    let missing: Vec<_> = CodeInk::ALL
        .into_iter()
        .filter(|ink| !shown(*ink))
        .collect();

    assert_eq!(missing, [CodeInk::Refused]);
}
