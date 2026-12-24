use std::ops::Range;

use proptest::{collection::vec, prelude::*};
use tiller_gcode::language::{Family, LineState, Meaning, OwnInstruction, Reference, Span};

use crate::{
    REFERENCE,
    lines::{fixtures, line, line_of_a_macro, line_of_a_macro_as_somebody_types_it},
};

fn is_blank(bytes: &[u8]) -> bool {
    bytes
        .iter()
        .all(|byte| matches!(byte, b' ' | 9..=13 | 0x1c..=0x1f))
}

fn assert_tiled(line: &[u8], spans: &[Span]) {
    let starts = spans.iter().map(|span| span.range.start);
    let ends = spans.iter().map(|span| span.range.end);

    let is_one_after_the_other = [0].into_iter().chain(ends).eq(starts.chain([line.len()]));

    assert!(is_one_after_the_other, "{line:?} {spans:?}");
    assert!(spans.iter().all(|span| !span.range.is_empty()), "{spans:?}");

    for span in spans.iter().filter(|span| span.meaning == Meaning::Blank) {
        assert!(is_blank(&line[span.range.clone()]), "{line:?} {spans:?}");
    }

    if let Ok(text) = str::from_utf8(line) {
        let is_whole = |range: &Range<usize>| text.get(range.clone()).is_some();

        assert!(spans.iter().all(|span| is_whole(&span.range)), "{text:?}");
    }
}

fn assert_all_tiled(text: &[u8], mut state: LineState) {
    for line in text.split_inclusive(|byte| *byte == b'\n') {
        let (spans, after) = REFERENCE.colour(line, state);

        assert_tiled(line, &spans);

        assert_eq!(after, state.after(line), "{line:?}");

        state = after;
    }
}

fn coloured(line: &str, before: LineState) -> Vec<(String, Meaning)> {
    let own = OwnInstruction::new("LOAD_FILAMENT", None);

    Reference::new([own])
        .colour(line.as_bytes(), before)
        .0
        .into_iter()
        .filter(|span| span.meaning != Meaning::Blank)
        .map(|span| (line[span.range].to_owned(), span.meaning))
        .collect()
}

fn assert_coloured(line: &str, before: LineState, wanted: &[(&str, Meaning)]) {
    let wanted: Vec<_> = wanted
        .iter()
        .map(|(text, meaning)| ((*text).to_owned(), *meaning))
        .collect();

    assert_eq!(coloured(line, before), wanted, "{line:?}");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4000))]

    #[test]
    fn spans_tile_any_bytes(bytes in vec(any::<u8>(), 0..200)) {
        assert_all_tiled(&bytes, LineState::FILE);
        assert_all_tiled(&bytes, LineState::MACRO);
    }

    #[test]
    fn spans_tile_any_lines(
        lines in vec(line(), 1..8),
        in_a_macro in vec(prop_oneof![line_of_a_macro(), line_of_a_macro_as_somebody_types_it()], 1..8),
    ) {
        assert_all_tiled(lines.concat().as_bytes(), LineState::FILE);
        assert_all_tiled(in_a_macro.concat().as_bytes(), LineState::MACRO);
    }
}

#[test]
fn spans_tile_every_slicers_file_and_nothing_in_it_is_refused() {
    for (name, text) in fixtures() {
        let mut state = LineState::FILE;

        assert_all_tiled(&text, state);

        for line in text.split_inclusive(|byte| *byte == b'\n') {
            let (spans, after) = REFERENCE.colour(line, state);

            let is_refused = spans.iter().any(|span| span.meaning == Meaning::Refused);

            assert!(!is_refused, "{name}: {}", String::from_utf8_lossy(line));

            state = after;
        }
    }
}

#[test]
fn an_instruction_is_coloured_by_what_it_does() {
    let kinds = [
        ("G1 X5", Family::Movement),
        ("G28", Family::Movement),
        ("m190 S60", Family::Heating),
        ("M106 S255", Family::Fans),
        ("SET_FAN_SPEED FAN=a SPEED=1", Family::Fans),
        ("M83", Family::Extrusion),
        ("SET_PRESSURE_ADVANCE ADVANCE=0.05", Family::Extrusion),
        ("LOAD_FILAMENT", Family::Macro),
        ("SOMETHING_ELSE", Family::Macro),
        ("SAVE_CONFIG", Family::Other),
        ("G29", Family::Foreign),
        ("M12345", Family::Foreign),
    ];

    for (line, family) in kinds {
        let first = coloured(line, LineState::FILE).remove(0).1;

        assert_eq!(first, Meaning::Instruction(family), "{line}");
    }
}

#[test]
fn parameters_numbers_and_texts_are_told_apart() {
    assert_coloured(
        "N7 G1 X-1.5*33",
        LineState::FILE,
        &[
            ("N7", Meaning::LineNumber),
            ("G1", Meaning::Instruction(Family::Movement)),
            ("X", Meaning::Parameter),
            ("-1.5", Meaning::Number),
            ("*33", Meaning::Checksum),
        ],
    );
    assert_coloured(
        "SET_PIN PIN=\"my pin\" VALUE=1 # on",
        LineState::FILE,
        &[
            ("SET_PIN", Meaning::Instruction(Family::Other)),
            ("PIN", Meaning::Parameter),
            ("=", Meaning::Equals),
            ("\"my pin\"", Meaning::Text),
            ("VALUE", Meaning::Parameter),
            ("=", Meaning::Equals),
            ("1", Meaning::Number),
            ("# on", Meaning::Comment),
        ],
    );
    assert_coloured(
        "M117 Layer 3 ; of 9",
        LineState::FILE,
        &[
            ("M117", Meaning::Instruction(Family::Other)),
            ("Layer 3 ; of 9", Meaning::Text),
        ],
    );
}

#[test]
fn what_klipper_would_refuse_is_marked() {
    let refused = [
        ("G1 X1..2", "1..2"),
        ("G1 X", "X"),
        ("SET_PIN PIN", "PIN"),
        ("RESPOND MSG=\"open", "MSG=\"open"),
        ("SET_PIN PIN=a VALUE=lots", "lots"),
        ("# hello", "# hello"),
    ];

    for (line, wanted) in refused {
        let marked: Vec<_> = coloured(line, LineState::FILE)
            .into_iter()
            .filter(|(_, meaning)| *meaning == Meaning::Refused)
            .map(|(text, _)| text)
            .collect();

        assert_eq!(marked, [wanted], "{line}");
    }
}

#[test]
fn the_comments_of_slicers_are_told_from_notes() {
    let comments = [
        (";TYPE:External perimeter", Meaning::Feature),
        (";TYPE:WALL-OUTER", Meaning::Feature),
        ("; FEATURE: Outer wall", Meaning::Feature),
        (";LAYER_CHANGE", Meaning::Layer),
        (";LAYER:12", Meaning::Layer),
        (";MESH:cube.stl", Meaning::Object),
        ("; printing object cube id:0 copy 0", Meaning::Object),
        ("; layer_height = 0.2", Meaning::Setting),
        ("; thumbnail begin 32x32 1234", Meaning::Picture),
        ("; just a note", Meaning::Comment),
    ];

    for (comment, meaning) in comments {
        assert_coloured(comment, LineState::FILE, &[(comment, meaning)]);
    }

    assert_coloured(
        "G28 ;LAYER:1",
        LineState::FILE,
        &[
            ("G28", Meaning::Instruction(Family::Movement)),
            (";LAYER:1", Meaning::Comment),
        ],
    );
}

#[test]
fn a_picture_goes_on_until_it_ends() {
    let begun = LineState::FILE.after(b"; thumbnail begin 32x32 1234\n");
    let ended = begun.after(b"; iVBORw0KGgo\n").after(b"; thumbnail end\n");

    assert_coloured(
        "; iVBORw0KGgo",
        begun,
        &[("; iVBORw0KGgo", Meaning::Picture)],
    );
    assert_coloured(
        "; iVBORw0KGgo",
        ended,
        &[("; iVBORw0KGgo", Meaning::Comment)],
    );

    assert_eq!(begun.after(b"G28\n"), LineState::FILE);
}

#[test]
fn a_template_goes_on_over_lines_and_hides_what_looks_like_an_end() {
    let open = LineState::MACRO.after(b"  {% set a = [\"%}\",\n");
    let closed = open.after(b"  2] %}\n");

    assert_coloured("  1, G28 ]", open, &[("  1, G28 ]", Meaning::Template)]);

    assert_eq!(closed, LineState::MACRO);
}

#[test]
fn a_macros_line_shows_its_templates_and_every_instruction_between_them() {
    assert_coloured(
        "{% if a %}G28{% else %}G1 X{x}{% endif %}",
        LineState::MACRO,
        &[
            ("{% if a %}", Meaning::Template),
            ("G28", Meaning::Instruction(Family::Movement)),
            ("{% else %}", Meaning::Template),
            ("G1", Meaning::Instruction(Family::Movement)),
            ("X", Meaning::Parameter),
            ("{x}", Meaning::Template),
            ("{% endif %}", Meaning::Template),
        ],
    );
}

proptest! {
    #[test]
    fn what_came_before_a_settled_line_makes_no_difference_after_it(
        lines in vec(line(), 1..12),
        settled in line().prop_filter("a comment settles nothing", |line| {
            LineState::is_settled_by(line.as_bytes())
        }),
    ) {
        let before = lines
            .iter()
            .fold(LineState::FILE, |state, line| state.after(line.as_bytes()));

        prop_assert_eq!(before.after(settled.as_bytes()), LineState::FILE);
    }
}

#[test]
fn a_comment_settles_nothing_since_it_may_be_a_line_of_a_picture() {
    let begun = LineState::FILE.after(b"; thumbnail begin 32x32 100\n");

    assert!(!LineState::is_settled_by(b"  ; iVBORw0KGgo\n"));
    assert!(LineState::is_settled_by(b"G28 ; home\n"));
    assert!(LineState::is_settled_by(b""));

    assert_ne!(begun, LineState::FILE);
    assert_eq!(begun.after(b"G28 ; home\n"), LineState::FILE);
}
