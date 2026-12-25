use proptest::{collection::vec, prelude::*};
use serde_json::Value;
use tiller_gcode::{
    language::{CommentGap, FormatOptions, Formatter, Instruction, LineState, apply},
    read_metadata,
};

use super::{
    REFERENCE,
    klipper::{Heard, hear},
    lines::{fixtures, line, line_of_a_macro, line_of_a_macro_as_somebody_types_it, rendered},
};

fn formatted(text: &[u8], options: FormatOptions, before: LineState) -> Vec<u8> {
    let edits = Formatter::new(&REFERENCE, options, before).text(text);

    apply(text, &edits)
}

fn tidy(text: &str) -> String {
    let tidied = formatted(text.as_bytes(), FormatOptions::default(), LineState::FILE);

    String::from_utf8(tidied).unwrap()
}

fn tidy_macro(text: &str) -> String {
    let tidied = formatted(text.as_bytes(), FormatOptions::default(), LineState::MACRO);

    String::from_utf8(tidied).unwrap()
}

fn options() -> impl Strategy<Value = FormatOptions> {
    let comments = prop_oneof![
        Just(CommentGap::AsWritten),
        (0u8..4).prop_map(CommentGap::Spaces),
        (0u16..60).prop_map(CommentGap::Column),
    ];

    (
        any::<bool>(),
        any::<bool>(),
        any::<bool>(),
        comments,
        proptest::option::of(0u32..3),
    )
        .prop_map(
            |(upper_case, single_spaces, no_indentation, comments, blank_lines)| FormatOptions {
                upper_case,
                single_spaces,
                no_indentation,
                comments,
                blank_lines,
            },
        )
}

fn everything_klipper_hears(text: &str) -> Vec<Heard> {
    let is_klippers_own = |name: &str| {
        REFERENCE
            .known(name)
            .is_some_and(Instruction::is_taken_by_klipper)
    };

    text.split('\n')
        .map(|line| hear(line, is_klippers_own))
        .filter(|heard| *heard != Heard::Nothing)
        .collect()
}

fn what_a_macro_becomes(text: &str) -> String {
    text.split('\n')
        .map(|line| {
            let line = line.split('#').next().unwrap_or_default();

            let cut = line
                .char_indices()
                .find(|(at, character)| {
                    *character == ';'
                        && line[..*at]
                            .chars()
                            .next_back()
                            .is_none_or(char::is_whitespace)
                })
                .map_or(line.len(), |(at, _)| at);

            rendered(&line[..cut]) + "\n"
        })
        .collect()
}

fn comments(text: &str) -> Vec<String> {
    text.split('\n')
        .map(str::trim)
        .filter(|line| line.starts_with(';'))
        .map(str::to_owned)
        .collect()
}

fn without_spaces_and_case(text: &str) -> String {
    text.chars()
        .filter(|character| !matches!(character, ' ' | '\t'..='\r' | '\u{1c}'..='\u{1f}'))
        .collect::<String>()
        .to_ascii_uppercase()
}

fn metadata_without_places(text: &[u8]) -> Value {
    let mut metadata =
        serde_json::to_value(read_metadata(std::io::Cursor::new(text)).unwrap().metadata).unwrap();

    let fields = metadata.as_object_mut().unwrap();

    fields.remove("gcode_start_byte");
    fields.remove("gcode_end_byte");

    metadata
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4000))]

    #[test]
    fn a_formatted_file_tells_klipper_exactly_what_it_did(
        lines in vec(line(), 1..8),
        options in options(),
    ) {
        let written = lines.concat();

        let tidied = formatted(written.as_bytes(), options, LineState::FILE);
        let tidied = String::from_utf8(tidied).unwrap();

        prop_assert_eq!(everything_klipper_hears(&written), everything_klipper_hears(&tidied));
        prop_assert_eq!(comments(&written), comments(&tidied));
        prop_assert_eq!(without_spaces_and_case(&written), without_spaces_and_case(&tidied));
    }

    #[test]
    fn a_formatted_macro_becomes_the_same_instructions(
        lines in vec(line_of_a_macro(), 1..6),
        options in options(),
    ) {
        let written = lines.concat();

        let tidied = formatted(written.as_bytes(), options, LineState::MACRO);
        let tidied = String::from_utf8(tidied).unwrap();

        prop_assert_eq!(
            everything_klipper_hears(&what_a_macro_becomes(&written)),
            everything_klipper_hears(&what_a_macro_becomes(&tidied))
        );
        prop_assert_eq!(without_spaces_and_case(&written), without_spaces_and_case(&tidied));
    }

    #[test]
    fn what_is_formatted_is_left_alone_the_next_time(
        lines in vec(line(), 1..8),
        in_a_macro in vec(prop_oneof![line_of_a_macro(), line_of_a_macro_as_somebody_types_it()], 1..8),
        options in options(),
    ) {
        for (text, before) in [(lines.concat(), LineState::FILE), (in_a_macro.concat(), LineState::MACRO)] {
            let once = formatted(text.as_bytes(), options, before);
            let twice = formatted(&once, options, before);

            prop_assert_eq!(String::from_utf8(once), String::from_utf8(twice));
        }
    }

    #[test]
    fn any_bytes_are_formatted_without_a_panic_and_only_once(
        bytes in vec(any::<u8>(), 0..200),
        options in options(),
        is_macro in any::<bool>(),
    ) {
        let before = if is_macro { LineState::MACRO } else { LineState::FILE };

        let once = formatted(&bytes, options, before);
        let twice = formatted(&once, options, before);

        prop_assert_eq!(once, twice);
    }

    #[test]
    fn edits_are_in_order_apart_and_change_something(
        lines in vec(line(), 1..8),
        options in options(),
    ) {
        let text = lines.concat();
        let edits = Formatter::new(&REFERENCE, options, LineState::FILE).text(text.as_bytes());

        prop_assert!(edits.windows(2).all(|pair| pair[0].range.end <= pair[1].range.start));
        prop_assert!(edits.iter().all(|edit| text[edit.range.clone()] != edit.text));
        prop_assert!(edits.iter().all(|edit| !edit.text.contains(['\n', '\r'])));
    }
}

#[test]
fn every_slicers_file_says_the_same_after_formatting() {
    for (name, text) in fixtures() {
        let tidied = formatted(&text, FormatOptions::default(), LineState::FILE);
        let again = formatted(&tidied, FormatOptions::default(), LineState::FILE);

        let before = String::from_utf8_lossy(&text);
        let after = String::from_utf8_lossy(&tidied);

        assert_eq!(
            everything_klipper_hears(&before),
            everything_klipper_hears(&after),
            "{name}"
        );
        assert_eq!(comments(&before), comments(&after), "{name}");
        assert_eq!(
            metadata_without_places(&text),
            metadata_without_places(&tidied),
            "{name}"
        );
        assert_eq!(tidied, again, "{name}");
    }
}

#[test]
fn a_line_gets_one_style() {
    let cases = [
        ("  g1x10y10;hi\n", "G1 X10 Y10 ;hi\n"),
        ("G1   X10\tE.50   ;  hi  \r\n", "G1 X10 E.50 ;  hi\r\n"),
        ("G1 X 10 Y- 5\n", "G1 X 10 Y- 5\n"),
        ("G1 X 10\n", "G1 X10\n"),
        (
            "set_pin  pin='My  Pin'  value=1 # On\n",
            "SET_PIN PIN='My  Pin' VALUE=1 # On\n",
        ),
        ("t0", "T0"),
    ];

    for (written, wanted) in cases {
        assert_eq!(tidy(written), wanted, "{written:?}");
    }
}

#[test]
fn what_means_something_as_it_is_written_stays() {
    let untouched = [
        ";TYPE:External perimeter\n",
        "  ;  LAYER_CHANGE\n",
        "; thumbnail begin 32x32 12\n; iVBO  Rw0K\n; thumbnail end\n",
        "; layer_height =  0.2\n",
        "; printing object  cube id:0 copy 0\n",
        "m117   Hello   there ; you  \n",
        "M118  a  b\n",
        "N10  g1  X5*71\n",
        "g1  X5*71\n",
        "echo  a   b\n",
        "RESPOND  MSG=\"open\n",
        "SET_PIN  PIN\n",
        "G1  X1..2\n",
        "# not  a comment to Klipper\n",
    ];

    for written in untouched {
        assert_eq!(tidy(written), written);
    }
}

#[test]
fn a_macro_of_the_printer_gets_its_text_as_it_was() {
    assert_eq!(
        tidy("  my_macro  a=1   B = 2  ; x\n"),
        "MY_MACRO  a=1   B = 2  ; x\n"
    );
    assert_eq!(tidy("M600  x5\n"), "M600  x5\n");
}

#[test]
fn an_unknown_spelling_is_not_corrected_into_a_move() {
    assert_eq!(tidy("G01 X5\n"), "G01 X5\n");
}

#[test]
fn blank_lines_are_collapsed_to_as_many_as_asked_for() {
    let text = "G28\n\n  \n\nG90\n\nM84\n";

    let none = FormatOptions {
        blank_lines: Some(0),
        ..FormatOptions::default()
    };
    let all = FormatOptions {
        blank_lines: None,
        ..FormatOptions::default()
    };

    assert_eq!(tidy(text), "G28\n\nG90\n\nM84\n");
    assert_eq!(
        formatted(text.as_bytes(), none, LineState::FILE),
        b"G28\nG90\nM84\n"
    );
    assert_eq!(
        formatted(text.as_bytes(), all, LineState::FILE),
        b"G28\n\n\n\nG90\n\nM84\n"
    );
}

#[test]
fn comments_line_up_in_a_column_and_long_lines_keep_one_space() {
    let options = FormatOptions {
        comments: CommentGap::Column(10),
        ..FormatOptions::default()
    };

    let text = "G28 ; home\nG1   X100 Y100 F3000;go\nm84;off\n";
    let wanted = "G28       ; home\nG1 X100 Y100 F3000 ;go\nM84       ;off\n";

    assert_eq!(
        formatted(text.as_bytes(), options, LineState::FILE),
        wanted.as_bytes()
    );
}

#[test]
fn a_macros_templates_and_indentation_stay() {
    let written = "  {% if a  %}\n    g1  X{ x }   F{ speed*60 }\n  {% endif  %}\n  {% set b = [1,\n     2,   3] %}\n  g28   x\n";
    let wanted = "  {% if a  %}\n    G1 X{ x } F{ speed*60 }\n  {% endif  %}\n  {% set b = [1,\n     2,   3] %}\n  G28 X\n";

    assert_eq!(tidy_macro(written), wanted);
}

#[test]
fn a_template_is_never_joined_to_or_parted_from_what_stands_beside_it() {
    assert_eq!(tidy_macro("G28  X {rest}\n"), "G28 X {rest}\n");
    assert_eq!(tidy_macro("G1  {moves}  F5\n"), "G1  {moves}  F5\n");
    assert_eq!(tidy_macro("G1  X{x}Y5\n"), "G1 X{x}Y5\n");
}

#[test]
fn only_what_was_asked_for_changes() {
    let nothing = FormatOptions {
        upper_case: false,
        single_spaces: false,
        no_indentation: false,
        comments: CommentGap::AsWritten,
        blank_lines: None,
    };

    let text = "  g1  x5   ;hi\n";

    assert_eq!(
        formatted(text.as_bytes(), nothing, LineState::FILE),
        text.as_bytes()
    );
}
