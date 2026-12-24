use proptest::prelude::*;

use crate::editor::{errand::Wish, find::Search, text::Text};

fn found(text: &str, words: &str, minds_case: bool, from: usize) -> Vec<usize> {
    let mut search = Search::default();

    search.look_for(words, minds_case);

    let mut hunt = search.begin(from, Wish::new());

    while hunt.go_on(&Text::from(text.as_bytes())) {}

    search.took(hunt);
    search.found_at().to_vec()
}

proptest! {
    #[test]
    fn what_is_found_does_not_hang_on_where_the_search_began(
        text in "[ab ]{0,60}",
        from in 0..60_usize,
    ) {
        let from = from.min(text.len());
        let wanted: Vec<_> = text.match_indices("ab").map(|(at, _)| at).collect();

        prop_assert_eq!(found(&text, "ab", true, from), wanted);
    }
}

#[test]
fn words_are_found_across_pieces_and_whatever_their_case() {
    let far = 256 * 1024 - 2;
    let text = format!("{}M190 S60\n{}m190", "x".repeat(far), "y".repeat(far));

    assert_eq!(found(&text, "m190", false, 0), [far, 2 * far + 9]);
    assert_eq!(found(&text, "m190", true, far + 1), [2 * far + 9]);
}

#[test]
fn more_than_can_be_kept_is_said_to_be_more() {
    let mut search = Search::default();

    search.look_for("x", false);

    let mut hunt = search.begin(0, Wish::new()).keeping_at_most(5);

    while hunt.go_on(&Text::from(b"xxxxxxxxxx".as_slice())) {}

    search.took(hunt);

    assert_eq!(
        search.in_words(&(0..0)).as_deref(),
        Some("More than 5 found")
    );
}
