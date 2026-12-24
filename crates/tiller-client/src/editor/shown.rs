use std::{fmt::Write, ops::Range};

const TAB: usize = 4;
const UNREADABLE: char = char::REPLACEMENT_CHARACTER;
const PICTURES_OF_CONTROLS: u32 = 0x2400;
const DELETE: u8 = 0x7f;
const PICTURE_OF_DELETE: char = '\u{2421}';

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Bend {
    written: usize,
    shown: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShownText {
    pub text: String,
    bends: Vec<Bend>,
    length: usize,
}

impl ShownText {
    pub fn of(line: &[u8]) -> Self {
        let mut shown = Self {
            length: line.len(),
            ..Self::default()
        };

        if line.iter().all(|byte| matches!(byte, b' '..=b'~'))
            && let Ok(plain) = str::from_utf8(line)
        {
            plain.clone_into(&mut shown.text);
            return shown;
        }

        let mut written = 0;
        let mut column = 0;

        for chunk in line.utf8_chunks() {
            for character in chunk.valid().chars() {
                match character {
                    '\t' => {
                        let wide = TAB - column % TAB;

                        shown.stand_in(written, 1, format_args!("{:wide$}", ""));
                        column += wide;
                    }

                    character if character.is_ascii_control() => {
                        shown.stand_in(written, 1, format_args!("{}", picture_of(character)));
                        column += 1;
                    }

                    character => {
                        shown.text.push(character);
                        column += 1;
                    }
                }

                written += character.len_utf8();
            }

            for _ in chunk.invalid() {
                shown.stand_in(written, 1, format_args!("{UNREADABLE}"));
                written += 1;
                column += 1;
            }
        }

        shown
    }

    fn stand_in(&mut self, written: usize, length: usize, by: std::fmt::Arguments<'_>) {
        self.bend(written);
        self.text.write_fmt(by).unwrap_or_default();
        self.bend(written + length);
    }

    fn bend(&mut self, written: usize) {
        let shown = self.text.len();

        if self
            .bends
            .last()
            .is_none_or(|last| last.written != written || last.shown != shown)
        {
            self.bends.push(Bend { written, shown });
        }
    }

    pub fn shown_at(&self, written: usize) -> usize {
        let written = written.min(self.length);
        let next = self.bends.partition_point(|bend| bend.written <= written);

        let from = next.checked_sub(1).map_or(
            Bend {
                written: 0,
                shown: 0,
            },
            |last| self.bends[last],
        );
        let until = self
            .bends
            .get(next)
            .map_or(self.text.len(), |bend| bend.shown);

        self.text
            .floor_char_boundary((from.shown + written - from.written).min(until))
    }

    pub fn written_at(&self, shown: usize) -> usize {
        let shown = self.text.floor_char_boundary(shown.min(self.text.len()));
        let next = self.bends.partition_point(|bend| bend.shown <= shown);

        let from = next.checked_sub(1).map_or(
            Bend {
                written: 0,
                shown: 0,
            },
            |last| self.bends[last],
        );
        let until = self
            .bends
            .get(next)
            .map_or(self.length, |bend| bend.written);

        (from.written + shown - from.shown).min(until)
    }

    pub fn shown_range(&self, written: &Range<usize>) -> Range<usize> {
        self.shown_at(written.start)..self.shown_at(written.end)
    }

    pub fn column_at(&self, written: usize) -> usize {
        self.text[..self.shown_at(written)].chars().count()
    }

    pub fn written_at_column(&self, column: usize) -> usize {
        let shown = self
            .text
            .char_indices()
            .nth(column)
            .map_or(self.text.len(), |(place, _)| place);

        self.written_at(shown)
    }
}

fn picture_of(control: char) -> char {
    if control == char::from(DELETE) {
        PICTURE_OF_DELETE
    } else {
        char::from_u32(PICTURES_OF_CONTROLS + u32::from(control)).unwrap_or(UNREADABLE)
    }
}

pub fn units_before(text: &str, byte: usize) -> usize {
    text[..text.floor_char_boundary(byte)]
        .encode_utf16()
        .count()
}

pub fn byte_after(text: &str, units: usize) -> usize {
    let mut left = units;

    text.char_indices()
        .find(|(_, character)| {
            let length = character.len_utf16();
            let is_here = left < length;

            left = left.saturating_sub(length);
            is_here
        })
        .map_or(text.len(), |(place, _)| place)
}
