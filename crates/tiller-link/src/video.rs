mod bounds;
mod colours;
mod mp4;
mod sequence;

use std::mem;

use rusty_h264_common::{YuvFrame, nal::split_annex_b};
use rusty_h264_decoder::{DecodeError, Decoder};

use self::{
    bounds::pictures_begun_within_bounds,
    mp4::{Head, KIND_OF_A_UNIT, pictures_in, write_a_unit},
    sequence::colours_in,
};
pub use self::{
    colours::{ChannelOrder, Colours, Matrix, Painted},
    mp4::ColourTags,
};
use crate::LinkError;

const A_WHOLE_PICTURE: u8 = 5;
const A_SEQUENCE: u8 = 7;
const PARAMETERS: [u8; 2] = [A_SEQUENCE, 8];
const MOST_FAILURES: usize = 5;
const MOST_FAILURES_OF_AN_UNKNOWN_KIND: usize = 1;
const MOST_OUT_OF_ORDER: usize = 16;

#[derive(Default)]
pub struct Video {
    film: Option<Film>,
}

struct Film {
    head: Head,
    decoder: Decoder,
    newest: Option<YuvFrame>,
    last_place: Option<i32>,
    passed_over: usize,
    failures: usize,
    waits_for_a_whole_picture: bool,
    written: Vec<u8>,
}

impl Video {
    pub fn take(&mut self, piece: &[u8]) -> Result<(), LinkError> {
        if Head::is_in(piece) {
            let head = Head::read(piece).ok_or(LinkError::UnreadableVideoHead)?;

            self.film = Some(Film::new(head));
        }

        let Some(film) = &mut self.film else {
            return Ok(());
        };

        pictures_in(piece).try_for_each(|picture| {
            let units = film.head.units(picture).collect::<Vec<_>>();

            film.take(&units)
        })
    }

    pub fn take_units(&mut self, picture: &[u8]) -> Result<(), LinkError> {
        let units = split_annex_b(picture)
            .into_iter()
            .filter(|unit| !unit.is_empty())
            .collect::<Vec<_>>();
        let sequence = units.iter().find(|unit| kind_of(unit) == A_SEQUENCE);

        let units = if let Some(sequence) = sequence {
            let (parameters, pictures) = units
                .iter()
                .partition::<Vec<&[u8]>, _>(|unit| PARAMETERS.contains(&kind_of(unit)));
            let mut written = Vec::new();

            for unit in parameters {
                write_a_unit(unit, &mut written);
            }

            let is_new = self
                .film
                .as_ref()
                .is_none_or(|film| film.head.parameters() != written);

            if is_new {
                self.film = Some(Film::new(Head::of(written, colours_in(sequence))));
            }

            pictures
        } else {
            units
        };

        match &mut self.film {
            Some(film) if !units.is_empty() => film.take(&units),
            _ => Ok(()),
        }
    }

    pub fn take_newest(&mut self) -> Option<(YuvFrame, ColourTags)> {
        let film = self.film.as_mut()?;
        let frame = film.newest.take()?;

        Some((frame, film.head.colours))
    }

    pub fn recycle(&mut self, frame: YuvFrame) {
        if let Some(film) = &mut self.film {
            film.decoder.recycle_frame(frame);
        }
    }
}

impl Film {
    fn new(head: Head) -> Self {
        Self {
            written: head.parameters().to_vec(),
            head,
            decoder: Decoder::new(),
            newest: None,
            last_place: None,
            passed_over: 0,
            failures: 0,
            waits_for_a_whole_picture: true,
        }
    }

    fn take(&mut self, units: &[&[u8]]) -> Result<(), LinkError> {
        let is_whole = units.iter().any(|unit| kind_of(unit) == A_WHOLE_PICTURE);

        if self.waits_for_a_whole_picture && !is_whole && self.failures > 0 {
            return Ok(());
        }

        let mut written = mem::take(&mut self.written);

        if is_whole {
            self.decoder = Decoder::new();
            written.clear();
            written.extend_from_slice(self.head.parameters());
        }

        for unit in units {
            write_a_unit(unit, &mut written);
        }

        let decoded = pictures_begun_within_bounds(&written).and_then(|begun| {
            let frame = self
                .decoder
                .decode(&written)
                .map_err(LinkError::UndecodableVideo)?;

            Ok((begun, frame))
        });

        written.clear();
        self.written = written;

        match decoded {
            Ok((begun, frame)) => {
                self.waits_for_a_whole_picture = false;

                if let Some(frame) = frame {
                    self.failures = 0;
                    self.show_in_order(frame, is_whole);
                }

                if begun > 1 {
                    while let Some(frame) = self.decoder.flush() {
                        self.show_in_order(frame, is_whole);
                    }
                }

                Ok(())
            }

            Err(why @ LinkError::VideoTooLarge) => Err(why),
            Err(why) => self.begin_anew(why),
        }
    }

    fn show_in_order(&mut self, frame: YuvFrame, is_whole: bool) {
        let place = self.decoder.last_poc();
        let comes_late = !is_whole
            && self.passed_over < MOST_OUT_OF_ORDER
            && self.last_place.is_some_and(|last| place < last);

        let of_no_use = if comes_late {
            self.passed_over += 1;
            Some(frame)
        } else {
            self.passed_over = 0;
            self.last_place = Some(place);
            self.newest.replace(frame)
        };

        if let Some(frame) = of_no_use {
            self.decoder.recycle_frame(frame);
        }
    }

    fn begin_anew(&mut self, why: LinkError) -> Result<(), LinkError> {
        self.failures += 1;

        let is_of_an_unknown_kind = matches!(
            why,
            LinkError::UndecodableVideo(DecodeError::Unsupported(_))
        );
        let most = if is_of_an_unknown_kind {
            MOST_FAILURES_OF_AN_UNKNOWN_KIND
        } else {
            MOST_FAILURES
        };

        if self.failures > most {
            return Err(why);
        }

        self.decoder = Decoder::new();
        self.written = self.head.parameters().to_vec();
        self.last_place = None;
        self.waits_for_a_whole_picture = true;
        Ok(())
    }
}

fn kind_of(unit: &[u8]) -> u8 {
    unit[0] & KIND_OF_A_UNIT
}

#[cfg(test)]
mod tests;
