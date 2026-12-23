use crate::{Mark, format};

const ROOM_FOR_A_LEVEL: f64 = 34.0;
const ROOM_FOR_A_NAME: f64 = 52.0;
const HALF_A_NAME: f64 = 20.0;
const WIDEST_BAR: f64 = 24.0;
const GAP: f64 = 2.0;
const THINNEST_BAR: f64 = 1.0;
const LEAST_HEIGHT: f64 = 2.0;
const NICE: [f64; 3] = [1.0, 2.0, 5.0];
const NICE_HOURS: [f64; 10] = [
    1.0 / 12.0,
    1.0 / 6.0,
    0.5,
    1.0,
    2.0,
    4.0,
    6.0,
    12.0,
    24.0,
    48.0,
];
const METRES_A_KILOMETRE: f64 = 1000.0;
const MINUTES_AN_HOUR: f64 = 60.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Unit {
    #[default]
    Metres,
    Hours,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BarSeries {
    pub unit: Unit,
    pub grain: &'static str,
    pub columns: Vec<Column>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Column {
    pub name: String,
    pub when: String,
    pub value: f64,
    pub shown: String,
    pub note: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bars {
    pub bars: Vec<Bar>,
    pub levels: Vec<Mark>,
    pub names: Vec<Mark>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bar {
    pub left: f64,
    pub width: f64,
    pub top: f64,
    pub height: f64,
    pub middle: f64,
}

impl BarSeries {
    pub fn in_words(&self) -> String {
        let columns: Vec<_> = self
            .columns
            .iter()
            .filter(|column| column.value > 0.0)
            .map(Column::in_words)
            .collect();

        if columns.is_empty() {
            "Nothing printed".to_owned()
        } else {
            columns.join(". ")
        }
    }

    pub fn index_at(&self, share: f64) -> Option<usize> {
        let last = self.columns.len().checked_sub(1)?;

        if !share.is_finite() {
            return None;
        }

        (0..last)
            .find(|index| share < edge(index + 1, self.columns.len()))
            .or(Some(last))
    }

    pub fn stepped(&self, from: Option<usize>, is_forward: bool) -> Option<usize> {
        let last = self.columns.len().checked_sub(1)?;

        Some(match from {
            None => last,
            Some(from) if is_forward => (from + 1).min(last),
            Some(from) => from.saturating_sub(1),
        })
    }

    pub fn draw(&self, width: f64, height: f64) -> Bars {
        let count = self.columns.len();

        if width < 1.0 || height < 1.0 || count == 0 {
            return Bars::default();
        }

        let highest = self
            .columns
            .iter()
            .map(|column| column.value)
            .fold(0.0, f64::max);
        let most_levels = (height / ROOM_FOR_A_LEVEL).floor().max(1.0);

        let step = self.unit.step(highest, most_levels);
        let steps = (highest / step).ceil().max(1.0);

        let top = steps * step;

        let slot = width * edge(1, count);
        let bar_width = (slot - GAP).clamp(THINNEST_BAR, WIDEST_BAR);

        let bars: Vec<_> = self
            .columns
            .iter()
            .enumerate()
            .map(|(index, column)| {
                let middle = width * edge(index, count) + slot / 2.0;
                let is_something = column.value > 0.0;
                let tall = if is_something {
                    (column.value / top * height).max(LEAST_HEIGHT)
                } else {
                    0.0
                };

                Bar {
                    left: rounded(middle - bar_width / 2.0),
                    width: rounded(bar_width),
                    top: rounded(height - tall),
                    height: rounded(tall),
                    middle: rounded(middle),
                }
            })
            .collect();

        Bars {
            levels: std::iter::successors(Some(0.0), |level| Some(level + 1.0))
                .take_while(|level| *level <= steps)
                .map(|level| Mark {
                    at: rounded(height - level / steps * height),
                    label: self.unit.level(level * step),
                })
                .collect(),
            names: self.names(&bars, slot, width),
            bars,
        }
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn names(&self, bars: &[Bar], slot: f64, width: f64) -> Vec<Mark> {
        let every = (ROOM_FOR_A_NAME / slot).ceil().max(1.0) as usize;

        bars.iter()
            .zip(&self.columns)
            .rev()
            .step_by(every)
            .map(|(bar, column)| Mark {
                at: bar.middle.min(width - HALF_A_NAME).max(HALF_A_NAME),
                label: column.name.clone(),
            })
            .collect()
    }
}

impl Column {
    pub fn in_words(&self) -> String {
        format!("{}: {}, {}", self.when, self.shown, self.note)
    }
}

impl Unit {
    fn step(self, highest: f64, most: f64) -> f64 {
        let fits = |step: &f64| (highest / step).ceil() <= most;

        if self == Self::Hours
            && let Some(step) = NICE_HOURS.into_iter().find(fits)
        {
            return step;
        }

        std::iter::successors(Some(0.1), |scale| Some(scale * 10.0))
            .take(12)
            .flat_map(|scale: f64| NICE.map(|nice| nice * scale))
            .find(fits)
            .unwrap_or_else(|| highest.max(1.0))
    }

    fn level(self, value: f64) -> String {
        let decimals = usize::from(value.fract() > 1e-6 && value < 10.0);

        match self {
            Self::Metres if value >= METRES_A_KILOMETRE => {
                let kilometres = value / METRES_A_KILOMETRE;
                let decimals = usize::from(kilometres.fract() > 1e-6);

                format!("{} km", format::fixed(kilometres, decimals))
            }

            Self::Metres => format!("{} m", format::fixed(value, decimals)),

            Self::Hours if value > 0.0 && value < 1.0 => {
                format!("{} min", format::fixed(value * MINUTES_AN_HOUR, 0))
            }

            Self::Hours => format!("{} h", format::fixed(value, decimals)),
        }
    }
}

#[allow(clippy::cast_precision_loss)]
fn edge(index: usize, count: usize) -> f64 {
    index as f64 / count as f64
}

fn rounded(place: f64) -> f64 {
    (place * 10.0).round() / 10.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn series(unit: Unit, values: &[f64]) -> BarSeries {
        BarSeries {
            unit,
            grain: "day",
            columns: values
                .iter()
                .enumerate()
                .map(|(index, value)| Column {
                    name: format!("{index}"),
                    when: format!("Day {index}"),
                    value: *value,
                    shown: format!("{value} m"),
                    note: "1 print".to_owned(),
                })
                .collect(),
        }
    }

    fn labels(marks: &[Mark]) -> Vec<&str> {
        marks.iter().map(|mark| mark.label.as_str()).collect()
    }

    #[test]
    fn bars_stand_on_the_ground_and_the_highest_stays_below_the_top_level() {
        let drawn = series(Unit::Metres, &[0.0, 30.0, 55.0]).draw(300.0, 180.0);

        assert_eq!(labels(&drawn.levels), ["0 m", "20 m", "40 m", "60 m"]);
        assert_eq!(drawn.levels[0].at, 180.0);
        assert_eq!(drawn.levels[3].at, 0.0);
        assert_eq!(drawn.bars[0].height, 0.0);
        assert_eq!(drawn.bars[1].height, 90.0);
        assert_eq!(drawn.bars[2].height, 165.0);
        assert_eq!(drawn.bars[2].top + drawn.bars[2].height, 180.0);
        assert_eq!(drawn.bars[1].middle, 150.0);
        assert_eq!(drawn.bars[1].width, WIDEST_BAR);
    }

    #[test]
    fn a_little_is_still_seen_and_many_bars_never_touch() {
        let mut values = vec![1.0; 62];

        values[0] = 0.000_1;

        let drawn = series(Unit::Metres, &values).draw(290.0, 180.0);

        assert_eq!(drawn.bars[0].height, LEAST_HEIGHT);

        for pair in drawn.bars.windows(2) {
            assert!(pair[1].left - (pair[0].left + pair[0].width) > GAP - 0.2);
        }

        for pair in drawn.names.windows(2) {
            assert!((pair[0].at - pair[1].at).abs() >= 2.0 * HALF_A_NAME - 8.0);
        }

        assert!(drawn.names[0].at <= 290.0 - HALF_A_NAME);
    }

    #[test]
    fn hours_step_as_a_clock_does() {
        let levels = |highest: f64| {
            let drawn = series(Unit::Hours, &[highest]).draw(300.0, 180.0);

            labels(&drawn.levels).join(" ")
        };

        assert_eq!(levels(0.4), "0 h 5 min 10 min 15 min 20 min 25 min");
        assert_eq!(levels(20.0), "0 h 4 h 8 h 12 h 16 h 20 h");
        assert_eq!(levels(410.0), "0 h 100 h 200 h 300 h 400 h 500 h");
        assert_eq!(levels(9_000.0), "0 h 2000 h 4000 h 6000 h 8000 h 10000 h");
    }

    #[test]
    fn long_lengths_are_told_in_kilometres() {
        let drawn = series(Unit::Metres, &[2_400.0]).draw(300.0, 180.0);

        assert_eq!(
            labels(&drawn.levels),
            ["0 m", "500 m", "1 km", "1.5 km", "2 km", "2.5 km"]
        );
    }

    #[test]
    fn nothing_printed_and_no_room_draw_no_bar() {
        assert_eq!(
            series(Unit::Metres, &[]).draw(300.0, 180.0),
            Bars::default()
        );
        assert_eq!(
            series(Unit::Metres, &[1.0]).draw(0.0, 180.0),
            Bars::default()
        );

        let nothing = series(Unit::Metres, &[0.0, 0.0]);

        assert_eq!(nothing.in_words(), "Nothing printed");
        assert!(
            nothing
                .draw(300.0, 180.0)
                .bars
                .iter()
                .all(|bar| bar.height == 0.0)
        );
    }

    #[test]
    fn a_bar_is_found_under_the_pointer_and_by_the_keys() {
        let three = series(Unit::Metres, &[1.0, 2.0, 3.0]);

        let under = [(-1.0, 0), (0.0, 0), (0.34, 1), (0.99, 2), (7.0, 2)];

        for (share, index) in under {
            assert_eq!(three.index_at(share), Some(index), "{share}");
        }

        assert_eq!(three.index_at(f64::NAN), None);
        assert_eq!(three.stepped(None, false), Some(2));
        assert_eq!(three.stepped(Some(2), true), Some(2));
        assert_eq!(three.stepped(Some(0), false), Some(0));
        assert_eq!(series(Unit::Metres, &[]).stepped(None, true), None);
        assert_eq!(three.columns[1].in_words(), "Day 1: 2 m, 1 print");
    }
}
