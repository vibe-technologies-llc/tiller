use std::io::{Read, Seek};

use crate::{
    GcodeError,
    first_layer::FirstLayer,
    lines::{Content, Lines},
    motion::Command,
    moves::Moves,
    object::{self, Boundary},
};

const WORTH_READING_THROUGH: u64 = 256 * 1024;
const FARTHEST_NEXT_LABEL: u64 = 4 * 1024 * 1024;
const MOST_READ: u64 = 64 * 1024 * 1024;

#[derive(Debug)]
pub struct FirstLabel {
    pub offset: u64,
    pub moves_so_far: Moves,
}

#[derive(Debug)]
struct Label {
    offset: u64,
    object: String,
}

impl Label {
    fn parse(offset: u64, code: &[u8]) -> Option<Self> {
        if Boundary::parse(code) != Some(Boundary::Start) {
            return None;
        }

        Some(Self {
            offset,
            object: object::name_in(&String::from_utf8_lossy(code))?.to_owned(),
        })
    }
}

enum Search {
    Found(Label),
    NoneBeforeTheEnd,
    GivenUp,
}

struct LaterParts<'a, R> {
    lines: &'a mut Lines<R>,
    moves: Moves,
    first_layer: &'a mut FirstLayer,
    most_read: u64,
}

pub fn draw_their_first_layers<R: Read + Seek>(
    lines: &mut Lines<R>,
    first_label: FirstLabel,
    first_layer: &mut FirstLayer,
) -> Result<(), GcodeError> {
    let most_read = lines.bytes_read() + MOST_READ;

    LaterParts {
        lines,
        moves: first_label.moves_so_far,
        first_layer,
        most_read,
    }
    .draw_from(first_label.offset)
}

impl<R: Read + Seek> LaterParts<'_, R> {
    fn draw_from(&mut self, first_label: u64) -> Result<(), GcodeError> {
        let Search::Found(mut label) = self.next_label(first_label, self.lines.size())? else {
            return Ok(());
        };

        while let Some(late) = self.late_label_of_the_same_object(label)?
            && let Some(next) = self.draw_the_part_after(&late)?
        {
            label = next;
        }

        Ok(())
    }

    fn late_label_of_the_same_object(
        &mut self,
        mut label: Label,
    ) -> Result<Option<Label>, GcodeError> {
        let mut end = self.lines.size();

        while end - label.offset > WORTH_READING_THROUGH {
            let middle = label.offset.midpoint(end);

            match self.next_label(middle, end)? {
                Search::Found(later) if later.object == label.object => label = later,
                Search::Found(_) | Search::NoneBeforeTheEnd => end = middle,
                Search::GivenUp => return Ok(None),
            }
        }

        Ok(Some(label))
    }

    fn next_label(&mut self, from: u64, end: u64) -> Result<Search, GcodeError> {
        self.lines.seek_to_line_after(from)?;

        while self.lines.position() < end {
            let is_too_far = self.lines.position() > from + FARTHEST_NEXT_LABEL;

            if is_too_far || self.has_read_enough() {
                return Ok(Search::GivenUp);
            }

            let Some(line) = self.lines.next()? else {
                break;
            };

            if let Some(Content::Code(code)) = line.content()
                && let Some(label) = Label::parse(line.offset, code)
            {
                return Ok(Search::Found(label));
            }
        }

        Ok(Search::NoneBeforeTheEnd)
    }

    fn draw_the_part_after(&mut self, late: &Label) -> Result<Option<Label>, GcodeError> {
        let mut next_part = None;

        self.moves.skip();
        self.lines.seek_to_line_after(late.offset)?;

        while !self.has_read_enough()
            && let Some(line) = self.lines.next()?
        {
            let code = match line.content() {
                Some(Content::Code(code)) if line.ends => code,

                Some(Content::Comment(comment)) => {
                    self.moves
                        .read_comment(comment.trim_start_matches(';').trim());

                    continue;
                }

                _ => continue,
            };

            if let Some(boundary) = Boundary::parse(code) {
                self.moves.read_boundary(boundary);

                next_part = Label::parse(line.offset, code)
                    .filter(|label| label.object != late.object)
                    .or(next_part);

                continue;
            }

            let is_above_the_first_layer = Command::parse(code)
                .and_then(|command| self.moves.stroke_of(&command))
                .is_some_and(|(stroke, drawn)| !self.first_layer.draw_later_part(&stroke, drawn));

            if is_above_the_first_layer && next_part.is_some() {
                break;
            }
        }

        Ok(next_part)
    }

    fn has_read_enough(&self) -> bool {
        self.lines.bytes_read() >= self.most_read
    }
}
