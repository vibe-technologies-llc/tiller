use std::collections::BTreeMap;

use tiller_protocol::{
    calls::lights::StripNow,
    lights::{LightPart, Rgbw, Stage, StageLooks, StageNow, StripSettings, picture_of},
};

use super::words::{colour_name, fit_to_read, on_screen};
use crate::format;

const MOST_DRAWN: usize = 1200;
const LONGEST: u32 = 100_000;
const SMALLEST_PITCH: f64 = 9.0;
const LARGEST_PITCH: f64 = 24.0;
const SHARE_OF_THE_GAP: f64 = 0.18;
const MARK_BELOW: f64 = 3.0;
const HEIGHT_OF_A_MARK: f64 = 22.0;
const BETWEEN_ROWS: f64 = 6.0;
const WIDTH_OF_A_LETTER: f64 = 7.5;
const NUMBER_FITS_FROM: f64 = 16.0;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StripPicture {
    pub in_words: String,
    pub parts: Vec<PartLine>,
    pub note: Option<String>,
    cells: Vec<[u8; 3]>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartLine {
    pub number: String,
    pub name: String,
    pub range: String,
    pub shows: String,
    first: usize,
    count: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DrawnStrip {
    pub height: f64,
    pub side: f64,
    pub cells: Vec<DrawnCell>,
    pub marks: Vec<DrawnMark>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawnCell {
    pub x: f64,
    pub y: f64,
    pub colour: [u8; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub struct DrawnMark {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub label: Option<String>,
}

impl StripPicture {
    pub fn for_show(lights: u32) -> Option<Self> {
        let part = |name: &str, first, last| LightPart {
            name: name.to_owned(),
            first,
            last,
            is_reversed: false,
            brightness: 100,
            always: None,
            looks: None,
        };
        let logo = lights / 4;

        let settings = StripSettings {
            parts: vec![part("Logo", 1, logo), part("Rail", logo + 1, lights)],
            ..StripSettings::default()
        };
        let halfway = StageNow {
            stage: Stage::Printing,
            progress: 0.5,
        };

        Self::of_a_draft(&settings, &StageLooks::default(), halfway, Some(lights))
    }

    pub(super) fn of_the_strip(strip: &StripNow) -> Option<Self> {
        let count = strip.leds.map_or(strip.pixels.len(), |leds| leds as usize);
        let mut pixels = strip.pixels.clone();

        pixels.resize(count.min(MOST_DRAWN), Rgbw::DARK);

        (count > 0).then(|| Self::drawn(&strip.settings, &pixels, count))
    }

    pub(super) fn of_a_draft(
        settings: &StripSettings,
        looks: &StageLooks,
        now: StageNow,
        leds: Option<u32>,
    ) -> Option<Self> {
        let count = leds.or_else(|| settings.parts.iter().map(|part| part.last).max())?;
        let drawn = u32::try_from(MOST_DRAWN).unwrap_or(u32::MAX).min(count);
        let mut pixels = vec![Rgbw::DARK; drawn as usize];
        let mut drawable = settings.clone();

        drawable
            .parts
            .retain(|part| part.first >= 1 && part.last >= part.first);

        for part in picture_of(&drawable, looks, &BTreeMap::new(), now, count.min(LONGEST)) {
            let lit = pixels.iter_mut().skip(part.first).take(part.count);

            for (pixel, colour) in lit.zip(part.pixels()) {
                *pixel = colour;
            }
        }

        (count > 0).then(|| Self::drawn(settings, &pixels, count as usize))
    }

    pub(super) fn drawn(settings: &StripSettings, pixels: &[Rgbw], count: usize) -> Self {
        let mut along = settings
            .parts
            .iter()
            .filter(|part| part.first >= 1 && part.last >= part.first)
            .collect::<Vec<_>>();

        along.sort_by_key(|part| part.first);

        let parts = along
            .into_iter()
            .enumerate()
            .map(|(at, part)| {
                let first = part.first as usize - 1;
                let length = (part.last - part.first) as usize + 1;

                let there = pixels
                    .get(first..pixels.len().min(first.saturating_add(length)))
                    .unwrap_or_default();

                PartLine {
                    number: (at + 1).to_string(),
                    name: fit_to_read(&part.name),
                    range: range_in_words(part.first, part.last),
                    shows: pixels_in_words(there),
                    first,
                    count: there.len(),
                }
            })
            .collect::<Vec<_>>();

        let what = if parts.is_empty() {
            pixels_in_words(pixels)
        } else {
            parts
                .iter()
                .map(|part| format!("{}, {}: {}", part.name, part.range, part.shows))
                .collect::<Vec<_>>()
                .join(". ")
        };

        Self {
            in_words: format!("{}. {what}.", format::counted(count, "light")),
            parts,
            note: (count > pixels.len())
                .then(|| format!("The first {} of {count} lights are drawn.", pixels.len())),
            cells: pixels.iter().copied().map(on_screen).collect(),
        }
    }

    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss
    )]
    pub fn laid_out(&self, width: f64) -> DrawnStrip {
        if self.cells.is_empty() || !width.is_finite() || width < SMALLEST_PITCH {
            return DrawnStrip::default();
        }

        let count = self.cells.len();
        let fit = (width / SMALLEST_PITCH).floor() as usize;

        let across = count.min(fit);
        let pitch = (width / across as f64).min(LARGEST_PITCH);

        let below = if self.parts.is_empty() {
            0.0
        } else {
            MARK_BELOW + HEIGHT_OF_A_MARK
        };
        let row_height = pitch + below;
        let top_of = |row: usize| row as f64 * (row_height + BETWEEN_ROWS);

        let cells = self
            .cells
            .iter()
            .enumerate()
            .map(|(light, colour)| DrawnCell {
                x: (light % across) as f64 * pitch,
                y: top_of(light / across),
                colour: *colour,
            })
            .collect();
        let marks = self
            .parts
            .iter()
            .flat_map(|part| part.marks(across, pitch))
            .map(|(row, mark)| DrawnMark {
                y: top_of(row) + pitch + MARK_BELOW,
                ..mark
            })
            .collect();
        let rows = count.div_ceil(across);

        DrawnStrip {
            height: top_of(rows - 1) + row_height,
            side: pitch * (1.0 - SHARE_OF_THE_GAP),
            cells,
            marks,
        }
    }
}

impl PartLine {
    #[allow(clippy::cast_precision_loss)]
    fn marks(&self, across: usize, pitch: f64) -> Vec<(usize, DrawnMark)> {
        let end = self.first + self.count;
        let mut marks = Vec::new();
        let mut from = self.first;

        while from < end {
            let row = from / across;
            let to = end.min((row + 1) * across);

            marks.push((
                row,
                DrawnMark {
                    x: (from % across) as f64 * pitch,
                    y: 0.0,
                    width: (to - from) as f64 * pitch - pitch * SHARE_OF_THE_GAP,
                    label: None,
                },
            ));
            from = to;
        }

        let widest = marks
            .iter()
            .enumerate()
            .max_by(|(_, one), (_, other)| one.1.width.total_cmp(&other.1.width))
            .map(|(at, _)| at);

        for (at, (_, mark)) in marks.iter_mut().enumerate() {
            let named = format!("{} {}", self.number, self.name);
            let room_for_the_name = named.chars().count() as f64 * WIDTH_OF_A_LETTER;

            mark.label = if widest == Some(at) && room_for_the_name <= mark.width {
                Some(named)
            } else {
                (mark.width >= NUMBER_FITS_FROM).then(|| self.number.clone())
            };
        }

        marks
    }
}

pub(super) fn range_in_words(first: u32, last: u32) -> String {
    if first == last {
        format!("light {first}")
    } else {
        format!("lights {first} to {last}")
    }
}

fn pixels_in_words(pixels: &[Rgbw]) -> String {
    let lit = pixels.iter().filter(|pixel| !pixel.is_dark()).count();

    let Some(first) = pixels.first() else {
        return "beyond the end of the strip".to_owned();
    };

    if pixels.iter().all(|pixel| pixel == first) {
        return colour_name(*first);
    }

    let mut names = Vec::<String>::new();

    for pixel in pixels.iter().filter(|pixel| !pixel.is_dark()) {
        let name = colour_name(*pixel);

        if !names.contains(&name) {
            names.push(name);
        }
    }

    let colours = match names.as_slice() {
        [one] => one.clone(),
        [one, other] => format!("{one} and {other}"),
        _ => "many colours".to_owned(),
    };

    if lit == pixels.len() {
        colours
    } else {
        format!("{colours}, {lit} of {} lit", pixels.len())
    }
}

#[cfg(test)]
mod tests {
    use tiller_protocol::lights::LightPart;

    use super::*;

    const WHITE: Rgbw = Rgbw::rgb(255, 255, 255);

    fn part(name: &str, first: u32, last: u32) -> LightPart {
        LightPart {
            name: name.to_owned(),
            first,
            last,
            is_reversed: false,
            brightness: 100,
            always: None,
            looks: None,
        }
    }

    fn picture(count: usize, parts: Vec<LightPart>) -> StripPicture {
        let settings = StripSettings {
            parts,
            ..StripSettings::default()
        };

        StripPicture::drawn(&settings, &vec![WHITE; count], count)
    }

    #[test]
    fn three_hundred_lights_stay_within_a_phone() {
        let picture = picture(300, vec![part("chamber", 1, 299), part("nozzle", 300, 300)]);
        let drawn = picture.laid_out(296.0);

        assert_eq!(drawn.cells.len(), 300);
        assert!(drawn.cells.iter().all(|cell| cell.x + drawn.side <= 296.0));
        assert!(
            drawn
                .cells
                .iter()
                .all(|cell| cell.y + drawn.side <= drawn.height)
        );
        assert!(drawn.marks.iter().all(|mark| mark.x + mark.width <= 296.0));
        assert!(drawn.side >= 7.0);
    }

    #[test]
    fn each_part_is_marked_under_its_lights_and_named_once() {
        let drawn =
            picture(40, vec![part("front", 21, 40), part("chamber", 1, 20)]).laid_out(960.0);
        let labels = drawn
            .marks
            .iter()
            .map(|mark| mark.label.as_deref())
            .collect::<Vec<_>>();

        assert_eq!(labels, [Some("1 chamber"), Some("2 front")]);
        assert!(drawn.marks[0].x + drawn.marks[0].width < drawn.marks[1].x);
    }

    #[test]
    fn a_part_of_one_light_is_still_named_in_the_list() {
        let picture = picture(60, vec![part("nozzle", 60, 60)]);

        assert_eq!(picture.parts[0].name, "nozzle");
        assert_eq!(picture.parts[0].range, "light 60");
        assert_eq!(picture.in_words, "60 lights. nozzle, light 60: white.");
    }

    #[test]
    fn colours_are_told_in_words() {
        let half = [Rgbw::rgb(0, 0, 255), Rgbw::DARK];

        assert_eq!(pixels_in_words(&half), "blue, 1 of 2 lit");
        assert_eq!(pixels_in_words(&[Rgbw::DARK; 2]), "dark");
        assert_eq!(pixels_in_words(&[Rgbw::rgb(24, 4, 0)]), "dim red");
    }

    #[test]
    fn a_part_that_ends_far_beyond_costs_no_more_than_what_is_drawn() {
        let settings = StripSettings {
            parts: vec![part("far", 1, u32::MAX)],
            ..StripSettings::default()
        };
        let now = StageNow::default();

        let picture =
            StripPicture::of_a_draft(&settings, &StageLooks::default(), now, None).unwrap();

        assert_eq!(picture.cells.len(), MOST_DRAWN);
        assert!(picture.note.is_some());
    }

    #[test]
    fn a_page_too_narrow_to_draw_on_draws_nothing() {
        assert_eq!(picture(3, vec![]).laid_out(0.0), DrawnStrip::default());
        assert_eq!(picture(3, vec![]).laid_out(f64::NAN), DrawnStrip::default());
    }
}
