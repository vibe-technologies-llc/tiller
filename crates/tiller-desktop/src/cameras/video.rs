use std::mem;

use rusty_h264_common::YuvFrame;
use rusty_h264_decoder::{DecodeError, Decoder};
use tiller_client::LONGEST_SIDE;

use super::{
    PictureTrouble,
    colours::Colours,
    mp4::{Head, KIND_OF_A_UNIT, pictures_in, write_a_unit},
    pixels::Pixels,
};

const A_WHOLE_PICTURE: u8 = 5;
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
    pub fn take(&mut self, piece: &[u8]) -> Result<(), PictureTrouble> {
        if Head::is_in(piece) {
            let head = Head::read(piece).ok_or(PictureTrouble::UnknownVideo(None))?;

            self.film = Some(Film::new(head));
        }

        let Some(film) = &mut self.film else {
            return Ok(());
        };

        pictures_in(piece).try_for_each(|picture| film.take(picture))
    }

    pub fn develop(&mut self, times: impl FnOnce((usize, usize)) -> usize) -> Option<Pixels> {
        let film = self.film.as_mut()?;
        let frame = film.newest.take()?;

        let pixels = film
            .colours()
            .paint(&frame, times((frame.width, frame.height)));

        film.decoder.recycle_frame(frame);
        Some(pixels)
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

    fn colours(&self) -> Colours {
        self.head.colours
    }

    fn take(&mut self, picture: &[u8]) -> Result<(), PictureTrouble> {
        let is_whole = self
            .head
            .units(picture)
            .any(|unit| unit[0] & KIND_OF_A_UNIT == A_WHOLE_PICTURE);

        if self.waits_for_a_whole_picture && !is_whole && self.failures > 0 {
            return Ok(());
        }

        let mut written = mem::take(&mut self.written);

        for unit in self.head.units(picture) {
            write_a_unit(unit, &mut written);
        }

        let decoded = self.decoder.decode(&written);

        written.clear();
        self.written = written;

        match decoded {
            Ok(Some(frame)) if is_too_large(&frame) => Err(PictureTrouble::UnknownVideo(None)),

            Ok(frame) => {
                self.waits_for_a_whole_picture = false;

                if let Some(frame) = frame {
                    self.failures = 0;
                    self.show_in_order(frame, is_whole);
                }

                Ok(())
            }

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

    fn begin_anew(&mut self, why: DecodeError) -> Result<(), PictureTrouble> {
        self.failures += 1;

        let most = if matches!(why, DecodeError::Unsupported(_)) {
            MOST_FAILURES_OF_AN_UNKNOWN_KIND
        } else {
            MOST_FAILURES
        };

        if self.failures > most {
            return Err(PictureTrouble::UnknownVideo(Some(why)));
        }

        self.decoder = Decoder::new();
        self.written = self.head.parameters().to_vec();
        self.last_place = None;
        self.waits_for_a_whole_picture = true;
        Ok(())
    }
}

fn is_too_large(frame: &YuvFrame) -> bool {
    let longest = usize::try_from(LONGEST_SIDE).unwrap_or(usize::MAX);

    frame.width > longest || frame.height > longest
}

#[cfg(test)]
mod tests;
