use std::ops::Range;

use memchr::{memchr, memchr_iter, memrchr};
use proptest::{collection::vec, prelude::*};

use crate::editor::text::Text;

const LARGEST: usize = 300_000;

#[derive(Clone, Debug)]
struct Swapped {
    at: usize,
    length: usize,
    by: Vec<u8>,
}

fn bytes() -> impl Strategy<Value = Vec<u8>> {
    prop_oneof![
        8 => vec(prop_oneof![Just(b'\n'), Just(b'\r'), Just(b'G'), any::<u8>()], 0..40),
        1 => (0..200_000_usize, 1..60_usize).prop_map(|(length, line)| {
            (0..length).map(|at| if at % line == 0 { b'\n' } else { b'x' }).collect()
        }),
    ]
}

fn swapped() -> impl Strategy<Value = Swapped> {
    let length = prop_oneof![4 => 0..30_usize, 1 => 0..150_000_usize];

    (0..LARGEST, length, bytes()).prop_map(|(at, length, by)| Swapped { at, length, by })
}

fn assert_same(text: &Text, wanted: &[u8]) {
    assert_eq!(text.len(), wanted.len());
    assert_eq!(text.lines(), memchr_iter(b'\n', wanted).count() + 1);
    assert!(*text.read(0..text.len()) == *wanted);
}

fn assert_lines_at(text: &Text, wanted: &[u8], at: usize) {
    let at = at.min(wanted.len());
    let start = memrchr(b'\n', &wanted[..at]).map_or(0, |line_break| line_break + 1);
    let line_break = memchr(b'\n', &wanted[at..]).map(|further| at + further);
    let line = memchr_iter(b'\n', &wanted[..at]).count();

    assert_eq!(text.line_at(at), line);
    assert_eq!(text.start_of_line(line), start);
    assert_eq!(text.start_of_the_line_with(at), start);
    assert_eq!(text.break_after(at), line_break);
    assert_eq!(text.byte(at), wanted.get(at).copied());
}

fn within(range: &Range<usize>, length: usize) -> Range<usize> {
    range.start.min(length)..range.end.min(length)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    #[test]
    fn a_text_is_what_a_plain_list_of_bytes_would_be(
        arriving in vec(bytes(), 0..6),
        swaps in vec(swapped(), 1..30),
        looked_at in vec(0..LARGEST, 4),
    ) {
        let mut text = Text::default();
        let mut wanted = Vec::new();

        for piece in &arriving {
            text.push(piece);
            wanted.extend_from_slice(piece);
        }

        assert_same(&text, &wanted);

        for Swapped { at, length, by } in &swaps {
            let range = within(&(*at..at + length), wanted.len());
            let kept = text.clone();
            let before = wanted.clone();

            let removed = text.replace(range.clone(), &Text::from(by.as_slice()));
            let gone: Vec<_> = wanted.splice(range.clone(), by.iter().copied()).collect();

            assert!(*removed.read(0..removed.len()) == *gone);
            assert_same(&text, &wanted);
            assert!(*kept.read(0..kept.len()) == *before);

            for place in &looked_at {
                assert_lines_at(&text, &wanted, *place);
            }

            let part = within(&(looked_at[0]..looked_at[0] + looked_at[1]), wanted.len());

            assert!(*text.part(part.clone()).read(0..part.len()) == wanted[part]);
        }
    }

    #[test]
    fn two_texts_are_the_same_whatever_pieces_they_came_in(
        whole in bytes(),
        cut in 0..LARGEST,
    ) {
        let cut = cut.min(whole.len());
        let mut in_pieces = Text::from(&whole[..cut]);

        in_pieces.replace(cut..cut, &Text::from(&whole[cut..]));

        assert_eq!(in_pieces, Text::from(whole.as_slice()));
    }
}

#[test]
fn typing_in_a_large_text_keeps_its_leaves_neither_tiny_nor_huge() {
    let mut text = Text::from(vec![b'x'; 1_000_000].as_slice());

    for typed in 0..100_000 {
        text.replace(
            500_000 + typed..500_000 + typed,
            &Text::from(b"y".as_slice()),
        );
    }

    let leaves = text.pieces(0..text.len()).count();

    assert_eq!(text.len(), 1_100_000);
    assert!((16..=70).contains(&leaves), "{leaves}");
}

#[test]
fn the_ending_of_a_line_does_not_belong_to_it() {
    let text = Text::from(b"G28\r\nG1\n\r\nM84".as_slice());

    let ends: Vec<_> = [0, 3, 4, 5, 7, 8, 9, 10, 12]
        .map(|at| text.end_of_the_line_with(at))
        .into();

    assert_eq!(ends, [3, 3, 3, 7, 7, 8, 8, 13, 13]);
}
