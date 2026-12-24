use proptest::{collection::vec, prelude::*};

use crate::editor::shown::{ShownText, byte_after, units_before};

proptest! {
    #[test]
    fn every_place_in_a_line_is_a_place_on_the_screen_and_back(
        line in vec(prop_oneof![Just(b'\t'), Just(b' '), Just(0xc3), Just(0xa4), any::<u8>()], 0..40),
    ) {
        let shown = ShownText::of(&line);

        prop_assert_eq!(shown.shown_at(0), 0);
        prop_assert_eq!(shown.shown_at(line.len()), shown.text.len());
        prop_assert_eq!(shown.written_at(shown.text.len()), line.len());

        let places: Vec<_> = (0..=line.len()).map(|at| shown.shown_at(at)).collect();

        prop_assert!(places.is_sorted());

        for at in 0..=line.len() {
            let back = shown.written_at(shown.shown_at(at));
            let is_in_a_character = str::from_utf8(&line[back..at])
                .is_err();

            prop_assert!(back == at || is_in_a_character, "{line:?} {at} {back}");
        }
    }

    #[test]
    fn units_of_a_browser_and_bytes_lead_to_each_other(text in "\\PC{0,20}") {
        for (at, _) in text.char_indices() {
            prop_assert_eq!(byte_after(&text, units_before(&text, at)), at);
        }
    }
}

#[test]
fn what_cannot_be_drawn_is_shown_as_something_that_can() {
    let shown = ShownText::of(b"a\tb\xffc\x07");

    assert_eq!(shown.text, "a   b\u{fffd}c\u{2407}");
    assert_eq!(shown.shown_range(&(1..2)), 1..4);
    assert_eq!(shown.written_at(4), 2);
    assert_eq!(shown.column_at(4), 6);
    assert_eq!(shown.written_at_column(6), 4);
}
