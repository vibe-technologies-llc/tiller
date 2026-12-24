use proptest::{collection::vec, prelude::*};

use crate::editor::{
    caret::Caret,
    manuscript::{Hand, Manuscript, Moved, Swap},
    text::Text,
};

const PLENTY: usize = 1 << 30;

fn swap(at: usize, length: usize, text: &str) -> Swap {
    Swap {
        range: at..at + length,
        text: Text::from(text.as_bytes()),
    }
}

fn type_in(manuscript: &mut Manuscript, text: &str) {
    for character in text.chars() {
        let at = manuscript.caret().head();
        let before = at
            .checked_sub(1)
            .and_then(|before| manuscript.text().byte(before));

        let hand = Hand::Types {
            begins_a_word: before == Some(b' ') && character != ' ',
        };

        manuscript.swap(
            swap(at, 0, &character.to_string()),
            hand,
            Caret::at(at + character.len_utf8()),
        );
    }
}

fn written(manuscript: &Manuscript) -> String {
    let text = manuscript.text();

    String::from_utf8(text.read(0..text.len()).into_owned()).unwrap()
}

fn hands() -> impl Strategy<Value = Hand> {
    prop_oneof![
        any::<bool>().prop_map(|begins_a_word| Hand::Types { begins_a_word }),
        Just(Hand::RemovesBefore),
        Just(Hand::RemovesAfter),
        Just(Hand::Composes),
        Just(Hand::DoesOneThing),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]

    #[test]
    fn undoing_goes_back_through_every_state_and_redoing_forward_again(
        steps in vec((vec((0..8_usize, 0..4_usize, "[a-c ]{0,3}"), 1..4), hands()), 1..20),
    ) {
        let mut manuscript = Manuscript::with_room_to_undo(PLENTY);
        let mut seen = vec![(manuscript.revision(), String::new())];

        for (swaps, hand) in steps {
            let mut from = 0;

            let swaps = swaps
                .into_iter()
                .map(|(gap, length, text)| {
                    let length_of_all = manuscript.text().len();
                    let start = (from + gap).min(length_of_all);
                    let end = (start + length).min(length_of_all);

                    from = end;
                    swap(start, end - start, &text)
                })
                .collect();

            manuscript.swap_all(swaps, hand, Caret::at(0));
            seen.push((manuscript.revision(), written(&manuscript)));
        }

        let last = written(&manuscript);

        while manuscript.undo() {
            let now = (manuscript.revision(), written(&manuscript));

            prop_assert!(seen.contains(&now), "{now:?} {seen:?}");
        }

        prop_assert_eq!(written(&manuscript), "");
        prop_assert!(manuscript.is_saved());

        while manuscript.redo() {}

        prop_assert_eq!(written(&manuscript), last);
    }

    #[test]
    fn a_place_goes_along_with_what_is_changed_before_it(
        text in "[a-z]{1,20}",
        at in 0..20_usize,
        gone in 0..6_usize,
        came in "[A-Z]{0,4}",
        place in 0..20_usize,
    ) {
        let at = at.min(text.len());
        let gone = gone.min(text.len() - at);
        let place = place.min(text.len() - 1);

        let changed = [&text[..at], &came, &text[at + gone..]].concat();
        let moved = Moved { at, gone, came: came.len() };

        match moved.carry(&(place..place + 1)) {
            Some(carried) => prop_assert_eq!(&changed[carried], &text[place..=place]),
            None => prop_assert!((at..at + gone).contains(&place)),
        }
    }
}

#[test]
fn what_is_typed_in_one_go_is_undone_word_by_word() {
    let mut manuscript = Manuscript::with_room_to_undo(PLENTY);
    let mut seen = Vec::new();

    type_in(&mut manuscript, "wait for it");

    while manuscript.undo() {
        seen.push(written(&manuscript));
    }

    assert_eq!(seen, ["wait for ", "wait ", ""]);

    manuscript.redo();
    manuscript.redo();

    assert_eq!(written(&manuscript), "wait for ");
    assert_eq!(manuscript.caret(), Caret::at(9));
}

#[test]
fn going_elsewhere_begins_a_new_step() {
    let mut manuscript = Manuscript::with_room_to_undo(PLENTY);

    type_in(&mut manuscript, "ab");
    manuscript.place(Caret::at(0));
    type_in(&mut manuscript, "c");

    assert!(manuscript.undo());
    assert_eq!(written(&manuscript), "ab");
}

#[test]
fn letters_taken_away_one_by_one_come_back_together() {
    let mut manuscript = Manuscript::with_room_to_undo(PLENTY);

    type_in(&mut manuscript, "M190");

    for at in (1..4).rev() {
        manuscript.swap(swap(at, 1, ""), Hand::RemovesBefore, Caret::at(at));
    }

    assert_eq!(written(&manuscript), "M");
    assert!(manuscript.undo());
    assert_eq!(written(&manuscript), "M190");
}

#[test]
fn undoing_back_to_what_was_saved_leaves_nothing_unsaved() {
    let mut manuscript = Manuscript::with_room_to_undo(PLENTY);

    type_in(&mut manuscript, "a");
    manuscript.was_saved_as(manuscript.revision());
    type_in(&mut manuscript, "b");

    assert!(!manuscript.is_saved());
    assert!(manuscript.undo());
    assert!(manuscript.is_saved());
    assert!(manuscript.undo());
    assert!(!manuscript.is_saved());
}

#[test]
fn only_so_much_is_kept_for_undoing_but_always_the_last_step() {
    let mut manuscript = Manuscript::with_room_to_undo(1000);

    for _ in 0..20 {
        let at = manuscript.text().len();

        manuscript.swap(swap(at, 0, "x"), Hand::DoesOneThing, Caret::at(at + 1));
    }

    let undone = std::iter::from_fn(|| manuscript.undo().then_some(())).count();

    assert_eq!(undone, 3);

    let mut tight = Manuscript::with_room_to_undo(0);

    type_in(&mut tight, "a");

    assert!(tight.undo());
}
