use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation;

use super::text::Text;

const WINDOW: usize = 256;
const LONGEST_WORD: usize = 4096;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Class {
    Blank,
    Word,
    Sign,
}

impl Class {
    fn of(byte: u8) -> Self {
        match byte {
            b' ' | b'\t' | b'\r' => Self::Blank,
            b'_' | b'.' | 0x80.. => Self::Word,
            byte if byte.is_ascii_alphanumeric() => Self::Word,
            _ => Self::Sign,
        }
    }
}

pub fn next_character(text: &Text, at: usize) -> usize {
    let line_end = text.end_of_the_line_with(at);

    if at >= line_end {
        return text.end_with_the_break(at);
    }

    let window = text.read(at..line_end.min(at + WINDOW));

    let first = window
        .utf8_chunks()
        .next()
        .map_or("", |chunk| chunk.valid());

    at + first.graphemes(true).next().map_or(1, str::len)
}

pub fn character_before(text: &Text, at: usize) -> usize {
    let line_start = text.start_of_the_line_with(at);

    if at <= line_start {
        return at
            .checked_sub(1)
            .map_or(0, |line_break| text.end_of_the_line_with(line_break));
    }

    let window = text.read(line_start.max(at.saturating_sub(WINDOW))..at);

    let last = window
        .utf8_chunks()
        .last()
        .filter(|chunk| chunk.invalid().is_empty())
        .and_then(|chunk| chunk.valid().graphemes(true).next_back());

    at - last.map_or(1, str::len)
}

pub fn at_a_character(text: &Text, at: usize) -> usize {
    let at = at.min(text.len());
    let line_end = text.end_of_the_line_with(at);

    if at >= line_end {
        return line_end;
    }

    let line_start = text.start_of_the_line_with(at);
    let from = line_start.max(at.saturating_sub(WINDOW));
    let window = text.read(from..line_end.min(at + WINDOW));

    let mut start = from;

    for chunk in window.utf8_chunks() {
        let valid = start..start + chunk.valid().len();

        if valid.contains(&at) {
            return chunk
                .valid()
                .grapheme_indices(true)
                .map(|(place, _)| valid.start + place)
                .take_while(|place| *place <= at)
                .last()
                .unwrap_or(at);
        }

        start = valid.end + chunk.invalid().len();

        if at < start {
            return at;
        }
    }

    at
}

pub fn next_word(text: &Text, at: usize) -> usize {
    let line_end = text.end_of_the_line_with(at);

    if at >= line_end {
        return text.end_with_the_break(at);
    }

    let ahead = text.read(at..line_end.min(at + LONGEST_WORD));
    let first = Class::of(ahead[0]);

    let same = ahead
        .iter()
        .take_while(|byte| first != Class::Blank && Class::of(**byte) == first)
        .count();
    let blank = ahead[same..]
        .iter()
        .take_while(|byte| Class::of(**byte) == Class::Blank)
        .count();

    at + same + blank
}

pub fn word_before(text: &Text, at: usize) -> usize {
    let line_start = text.start_of_the_line_with(at);

    if at <= line_start {
        return character_before(text, at);
    }

    let behind = text.read(line_start.max(at.saturating_sub(LONGEST_WORD))..at);

    let blank = behind
        .iter()
        .rev()
        .take_while(|byte| Class::of(**byte) == Class::Blank)
        .count();
    let word = &behind[..behind.len() - blank];

    let same = word.last().map_or(0, |last| {
        word.iter()
            .rev()
            .take_while(|byte| Class::of(**byte) == Class::of(*last))
            .count()
    });

    at - blank - same
}

pub fn word_around(text: &Text, at: usize) -> Range<usize> {
    let line = text.start_of_the_line_with(at)..text.end_of_the_line_with(at);
    let from = line.start.max(at.saturating_sub(LONGEST_WORD));
    let until = line.end.min(at + LONGEST_WORD);

    let window = text.read(from..until);
    let (before, after) = window.split_at(at.min(until) - from);

    let class_at_the_place = |byte: Option<&u8>| byte.map(|byte| Class::of(*byte));
    let class = match (
        class_at_the_place(before.last()),
        class_at_the_place(after.first()),
    ) {
        (Some(Class::Word), _) | (_, Some(Class::Word)) => Class::Word,
        (_, Some(next)) => next,
        (Some(last), None) => last,
        (None, None) => return at..at,
    };

    let of_the_class = |byte: &&u8| Class::of(**byte) == class;

    let start = at - before.iter().rev().take_while(of_the_class).count();
    let end = at + after.iter().take_while(of_the_class).count();

    start..end
}

pub fn first_sign_of_the_line(text: &Text, at: usize) -> usize {
    let start = text.start_of_the_line_with(at);
    let end = text.end_of_the_line_with(at).min(start + LONGEST_WORD);

    let blank = text
        .read(start..end)
        .iter()
        .take_while(|byte| Class::of(**byte) == Class::Blank)
        .count();

    start + blank
}
