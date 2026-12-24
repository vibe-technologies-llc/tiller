use proptest::{collection::vec, prelude::*};

use crate::editor::{
    text::Text,
    walking::{
        at_a_character, character_before, next_character, next_word, word_around, word_before,
    },
};

const SMILE_OF_A_FAMILY: &str = "👨\u{200d}👩\u{200d}👧";

fn stops(text: &str, step: fn(&Text, usize) -> usize, from: usize) -> Vec<usize> {
    let text = Text::from(text.as_bytes());

    let mut stops: Vec<_> = std::iter::successors(Some(from), |at| {
        let next = step(&text, *at);

        (next != *at).then_some(next)
    })
    .collect();

    stops.sort_unstable();
    stops
}

proptest! {
    #[test]
    fn a_walk_forth_and_one_back_stop_at_the_same_places(
        bytes in vec(prop_oneof![Just(b'\n'), Just(b'\r'), Just(b' '), Just(0xcc), Just(0x81), any::<u8>()], 0..60),
    ) {
        let text = Text::from(bytes.as_slice());
        let mut at = 0;

        while at < text.len() {
            let next = next_character(&text, at);

            prop_assert!(next > at);
            prop_assert_eq!(character_before(&text, next), at, "{:?}", bytes);
            prop_assert_eq!(at_a_character(&text, at), at);
            prop_assert!(next_word(&text, at) > at);
            prop_assert!(word_before(&text, next) < next);
            at = next;
        }
    }
}

#[test]
fn what_looks_like_one_character_is_one_step() {
    let text = format!("e\u{301}{SMILE_OF_A_FAMILY}\r\nx");
    let end = text.len();

    assert_eq!(
        stops(&text, next_character, 0),
        [0, 3, end - 3, end - 1, end]
    );
    assert_eq!(
        stops(&text, character_before, end),
        [0, 3, end - 3, end - 1, end]
    );
}

#[test]
fn a_word_ends_where_its_kind_does() {
    let line = "SET_PIN PIN=fan  ; ok";

    assert_eq!(stops(line, next_word, 0), [0, 8, 11, 12, 17, 19, 21]);
    assert_eq!(
        stops(line, word_before, line.len()),
        [0, 8, 11, 12, 17, 19, 21]
    );

    let text = Text::from(line.as_bytes());

    assert_eq!(word_around(&text, 9), 8..11);
    assert_eq!(word_around(&text, 11), 8..11);
    assert_eq!(word_around(&text, 12), 12..15);
    assert_eq!(word_around(&text, 16), 15..17);
}
