use std::io::{Read, Seek};

use crate::{
    GcodeError, PrintObject,
    first_layer::FirstLayer,
    lines::{Content, Lines},
    motion::Command,
    moves::{self, Moves},
    object::{self, Boundary},
    printed_part::{AT_THE_PART, Evidence, HOWEVER_FAR, Part, Parts, Place},
};

const WORTH_READING_THROUGH: u64 = 256 * 1024;
const NOTHING_WITHIN_AN_OUTLINE: u64 = 256 * 1024;
const FARTHEST_THAT_TELLS: u64 = 4 * 1024 * 1024;
const MOST_READ: u64 = 64 * 1024 * 1024;

#[derive(Debug)]
pub struct FirstLabel {
    pub offset: u64,
    pub moves_so_far: Moves,
}

enum Search {
    Found {
        place: Place,
        is_past_another_label: bool,
    },
    NoneBeforeTheEnd,
    GivenUp,
}

#[derive(Debug, Default)]
struct Unlabelled {
    is_the_layer_drawn: Option<bool>,
}

impl Unlabelled {
    fn begin_a_layer(&mut self) -> bool {
        self.is_the_layer_drawn.replace(false) == Some(true)
    }

    fn awaits_a_stroke(&self) -> bool {
        self.is_the_layer_drawn == Some(false)
    }

    fn draw(&mut self) {
        self.is_the_layer_drawn = self.is_the_layer_drawn.map(|_| true);
    }
}

struct LaterParts<'a, R> {
    lines: &'a mut Lines<R>,
    moves: Moves,
    parts: Parts,
    asks_the_outlines: bool,
    first_layer: &'a mut FirstLayer,
    most_read: u64,
}

pub fn draw_their_first_layers<R: Read + Seek>(
    lines: &mut Lines<R>,
    first_label: FirstLabel,
    objects: &[PrintObject],
    first_layer: &mut FirstLayer,
) -> Result<(), GcodeError> {
    let most_read = lines.bytes_read() + MOST_READ;
    let parts = Parts::of(objects);

    LaterParts {
        lines,
        moves: first_label.moves_so_far,
        asks_the_outlines: parts.share_names(),
        parts,
        first_layer,
        most_read,
    }
    .draw_from(first_label.offset)
}

impl<R: Read + Seek> LaterParts<'_, R> {
    fn draw_from(&mut self, first_label: u64) -> Result<(), GcodeError> {
        let mut place = match self.place_after(first_label, self.lines.size())? {
            Search::Found {
                place,
                is_past_another_label: false,
            } => Some(place),

            Search::Found { .. } | Search::NoneBeforeTheEnd => {
                self.draw_up_to_the_next_part(first_label, None)?
            }

            Search::GivenUp => None,
        };

        while let Some(told) = place
            && let Some(late) = self.late_place_of_the_same_part(told)?
        {
            place = self.draw_up_to_the_next_part(late.offset, Some(&late.part))?;
        }

        Ok(())
    }

    fn late_place_of_the_same_part(
        &mut self,
        mut place: Place,
    ) -> Result<Option<Place>, GcodeError> {
        let mut end = self.lines.size();

        while end - place.offset > WORTH_READING_THROUGH {
            let middle = place.offset.midpoint(end);

            match self.place_after(middle, end)? {
                Search::Found { place: later, .. } if later.is_further_up_the_part_of(&place) => {
                    place = later;
                }

                Search::Found { .. } | Search::NoneBeforeTheEnd => end = middle,
                Search::GivenUp => return Ok(None),
            }
        }

        Ok(Some(place))
    }

    fn place_after(&mut self, from: u64, end: u64) -> Result<Search, GcodeError> {
        let mut moves = self.moves.after_a_skip();
        let mut evidence = Evidence::default();
        let mut unlabelled = Unlabelled::default();
        let mut labels_begun = 0_usize;

        self.lines.seek_to_line_after(from)?;

        while self.lines.position() < end {
            let is_too_far = self.lines.position() > from + FARTHEST_THAT_TELLS;

            self.asks_the_outlines |= is_too_far;

            if self.asks_the_outlines
                && let Some(place) = evidence.place()
            {
                return Ok(Search::Found {
                    place,
                    is_past_another_label: labels_begun > 1,
                });
            }

            if is_too_far || self.has_read_enough() {
                return Ok(Search::GivenUp);
            }

            let Some(line) = self.lines.next()? else {
                break;
            };

            let code = match line.content() {
                Some(Content::Code(code)) => code,

                Some(Content::Comment(comment)) => {
                    let comment = comment.trim_start_matches(';').trim();

                    moves.read_comment(comment);

                    if moves::begins_a_layer(comment) {
                        self.asks_the_outlines |= unlabelled.begin_a_layer();
                    }

                    continue;
                }

                None => continue,
            };

            if let Some(boundary) = Boundary::parse(code) {
                labels_begun += usize::from(boundary == Boundary::Start);

                if let Some(place) = place_labelled(&self.parts, line.offset, boundary, code) {
                    return Ok(Search::Found {
                        place,
                        is_past_another_label: labels_begun > 1,
                    });
                }

                evidence.forget();
                unlabelled = Unlabelled::default();

                continue;
            }

            let is_worth_parsing = !evidence.has_told() || unlabelled.awaits_a_stroke();

            if is_worth_parsing
                && line.ends
                && let Some(command) = Command::parse(code)
                && let Some((stroke, drawn)) = moves.stroke_of(&command)
            {
                let farthest = farthest_that_counts(line.offset.saturating_sub(from));

                evidence.read(line.offset, (&stroke, drawn), &mut self.parts, farthest);
                unlabelled.draw();
            }
        }

        Ok(Search::NoneBeforeTheEnd)
    }

    fn draw_up_to_the_next_part(
        &mut self,
        from: u64,
        part: Option<&Part>,
    ) -> Result<Option<Place>, GcodeError> {
        let is_another = |place: &Place| part != Some(&place.part);

        let mut next_part = None;
        let mut evidence = Evidence::default();

        self.moves.skip();
        self.moves.read_boundary(Boundary::Start);
        self.lines.seek_to_line_after(from)?;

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
                evidence.forget();

                next_part = place_labelled(&self.parts, line.offset, boundary, code)
                    .filter(is_another)
                    .or(next_part);

                continue;
            }

            let Some((stroke, drawn)) =
                Command::parse(code).and_then(|command| self.moves.stroke_of(&command))
            else {
                continue;
            };

            if self.asks_the_outlines && next_part.is_none() {
                evidence.read(line.offset, (&stroke, drawn), &mut self.parts, AT_THE_PART);
                next_part = evidence.place().filter(is_another);
            }

            let is_above_the_first_layer = !self.first_layer.draw_later_part(&stroke, drawn);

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

fn farthest_that_counts(read_so_far: u64) -> f64 {
    if read_so_far > NOTHING_WITHIN_AN_OUTLINE {
        HOWEVER_FAR
    } else {
        AT_THE_PART
    }
}

fn place_labelled(parts: &Parts, offset: u64, boundary: Boundary, code: &[u8]) -> Option<Place> {
    if boundary != Boundary::Start {
        return None;
    }

    Some(Place {
        offset,
        part: parts.named(object::name_in(&String::from_utf8_lossy(code))?)?,
        height: None,
    })
}
