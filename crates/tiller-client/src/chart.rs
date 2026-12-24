use std::{ops::RangeInclusive, time::Duration};

use crate::{Degrees, Reading, Session, Thermal, format, sensors};

const PLAUSIBLE: RangeInclusive<f64> = -273.15..=2000.0;
const ROOM_FOR_A_LEVEL: f64 = 34.0;
const ROOM_FOR_A_MOMENT: f64 = 60.0;
const ROOM_FOR_A_NAME: f64 = 17.0;
const LEAST_TOP: f64 = 50.0;
const HEADROOM: f64 = 1.03;
const LEVEL_STEPS: [f64; 7] = [10.0, 20.0, 25.0, 50.0, 100.0, 250.0, 500.0];
const MINUTE_STEPS: [u32; 5] = [1, 2, 5, 10, 20];
const MINUTE: f64 = 60.0;
const HALF_A_DOT: f64 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plot {
    pub width: f64,
    pub height: f64,
    pub span: Duration,
}

pub type Stroke = Vec<[f64; 2]>;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chart {
    pub lines: Vec<ChartLine>,
    pub levels: Vec<Mark>,
    pub moments: Vec<Mark>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub at: f64,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChartLine {
    pub name: String,
    pub colour: usize,
    pub readings: Vec<Stroke>,
    pub targets: Vec<Stroke>,
    pub name_at: f64,
    pub words: String,
}

pub(crate) struct Curve {
    pub name: String,
    pub colour: usize,
    pub degrees: Degrees,
    pub newest_first: Vec<Reading>,
}

impl Curve {
    pub fn all(session: &Session, span: Duration) -> Vec<Self> {
        let seconds = usize::try_from(span.as_secs()).unwrap_or(usize::MAX);
        let history = session.temperatures();
        let degrees = session.units().degrees;

        let of_klipper = Thermal::all(session).into_iter().filter_map(|thermal| {
            let readings = history.readings(&thermal.object)?;

            Some(Self {
                name: thermal.name,
                colour: thermal.line?,
                degrees,
                newest_first: readings
                    .rev()
                    .take(seconds.saturating_add(1))
                    .map(|reading| in_degrees(believable(reading), degrees))
                    .collect(),
            })
        });
        let of_sensors = sensors::listed(session).into_iter().filter_map(|listed| {
            let unit = listed.unit()?.clone();
            let colour = listed.line?;
            let readings = session.sensors().history().readings(&listed.key)?;

            Some(Self {
                name: listed.name,
                colour,
                degrees,
                newest_first: readings
                    .rev()
                    .take(seconds.saturating_add(1))
                    .map(|reading| {
                        let celsius = Reading {
                            temperature: reading.temperature.map(|told| unit.celsius(told)),
                            ..Reading::default()
                        };

                        in_degrees(believable(&celsius), degrees)
                    })
                    .collect(),
            })
        });

        of_klipper.chain(of_sensors).collect()
    }

    fn temperatures(&self) -> impl Iterator<Item = f64> {
        self.newest_first
            .iter()
            .filter_map(|reading| reading.temperature)
    }

    pub fn shown(&self, temperature: Option<f64>) -> String {
        format::with_unit(temperature, 1, self.degrees.sign())
    }

    fn words(&self) -> Option<String> {
        let now = self.newest_first.first()?.temperature;
        let lowest = self.temperatures().reduce(f64::min)?;
        let highest = self.temperatures().reduce(f64::max)?;
        Some(format!(
            "{}: {}, lowest {}, highest {}",
            self.name,
            self.shown(now),
            self.shown(Some(lowest)),
            self.shown(Some(highest))
        ))
    }
}

impl Chart {
    pub const SPAN: Duration = Duration::from_mins(20);

    pub fn of(session: &Session, plot: Plot) -> Self {
        let is_old = session.known().old_since.is_some();
        let newest_second = session
            .temperatures()
            .newest_at()
            .map_or(0, |newest| newest.as_secs());

        Self::draw(&Curve::all(session, plot.span), plot, newest_second, is_old)
    }

    pub fn in_words(&self) -> String {
        let lines: Vec<_> = self.lines.iter().map(|line| line.words.as_str()).collect();

        lines.join(". ")
    }

    pub(crate) fn draw(curves: &[Curve], plot: Plot, newest_second: u64, is_old: bool) -> Self {
        let has_room = plot.width >= 1.0 && plot.height >= 1.0 && !plot.span.is_zero();

        if !has_room {
            return Self::default();
        }

        let range = Range::around(curves, plot.height);
        let columns = Columns::over(plot, newest_second);

        let mut lines: Vec<_> = curves
            .iter()
            .filter_map(|curve| {
                let strokes = |look: fn(&Reading) -> Option<f64>| {
                    columns.strokes(&curve.newest_first, |reading| {
                        look(reading).map(|degrees| range.height_of(degrees))
                    })
                };
                let readings = strokes(|reading| reading.temperature);
                let ends_at = readings.last()?.last()?[1];

                Some(ChartLine {
                    name: curve.name.clone(),
                    colour: curve.colour,
                    targets: strokes(|reading| reading.target),
                    name_at: ends_at,
                    words: curve.words()?,
                    readings,
                })
            })
            .collect();

        spread_the_names(&mut lines, plot.height);

        Self {
            levels: range.marks(),
            moments: moments(plot, is_old),
            lines,
        }
    }
}

fn believable(reading: &Reading) -> Reading {
    let plausible = |value: Option<f64>| value.filter(|value| PLAUSIBLE.contains(value));

    Reading {
        temperature: plausible(reading.temperature),
        target: plausible(reading.target).filter(|target| *target > 0.0),
        output: reading.output,
    }
}

fn in_degrees(reading: Reading, degrees: Degrees) -> Reading {
    let shown = |value: Option<f64>| value.map(|celsius| degrees.of(celsius));

    Reading {
        temperature: shown(reading.temperature),
        target: shown(reading.target),
        output: reading.output,
    }
}

struct Range {
    bottom: f64,
    top: f64,
    step: f64,
    height: f64,
}

impl Range {
    fn around(curves: &[Curve], height: f64) -> Self {
        let values = || {
            curves.iter().flat_map(|curve| {
                curve
                    .newest_first
                    .iter()
                    .flat_map(|reading| [reading.temperature, reading.target])
                    .flatten()
            })
        };
        let lowest = values().fold(0.0, f64::min);
        let highest = values().fold(LEAST_TOP, |highest, value| highest.max(value * HEADROOM));
        let most = (height / ROOM_FOR_A_LEVEL).floor().max(1.0);

        let fitted = |step: f64| Self {
            bottom: (lowest / step).floor() * step,
            top: (highest / step).ceil() * step,
            step,
            height,
        };

        LEVEL_STEPS
            .into_iter()
            .map(fitted)
            .find(|range| (range.top - range.bottom) / range.step <= most)
            .unwrap_or_else(|| {
                let highest_step = LEVEL_STEPS[LEVEL_STEPS.len() - 1];
                let whole = fitted(highest_step);

                Self {
                    step: whole.top - whole.bottom,
                    ..whole
                }
            })
    }

    fn height_of(&self, degrees: f64) -> f64 {
        let share = (degrees - self.bottom) / (self.top - self.bottom);

        rounded((1.0 - share) * self.height)
    }

    fn marks(&self) -> Vec<Mark> {
        std::iter::successors(Some(self.bottom), |level| Some(level + self.step))
            .take_while(|level| *level <= self.top)
            .map(|level| Mark {
                at: self.height_of(level),
                label: format!("{}°", format::fixed(level, 0)),
            })
            .collect()
    }
}

pub(crate) fn strokes_between(
    plot: Plot,
    newest_second: u64,
    newest_first: &[Reading],
    lowest: f64,
    highest: f64,
) -> Vec<Stroke> {
    let height_of = |value: f64| {
        let share = if highest > lowest {
            (value - lowest) / (highest - lowest)
        } else {
            0.5
        };

        rounded((1.0 - share) * plot.height)
    };

    Columns::over(plot, newest_second)
        .strokes(newest_first, |reading| reading.temperature.map(height_of))
}

struct Columns {
    width: f64,
    seconds: f64,
    seconds_each: u64,
    newest_second: u64,
}

impl Columns {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn over(plot: Plot, newest_second: u64) -> Self {
        let seconds = plot.span.as_secs_f64();
        let columns = (plot.width / 2.0 - 1.0).floor().max(1.0);

        Self {
            width: plot.width,
            seconds,
            seconds_each: (seconds / columns).ceil().max(1.0) as u64,
            newest_second,
        }
    }

    #[allow(clippy::cast_precision_loss)]
    fn place_of(&self, age: usize) -> f64 {
        rounded((1.0 - age as f64 / self.seconds) * self.width)
    }

    fn strokes(
        &self,
        newest_first: &[Reading],
        height_of: impl Fn(&Reading) -> Option<f64>,
    ) -> Vec<Stroke> {
        let mut strokes: Vec<Stroke> = Vec::new();
        let mut current = Stroke::new();
        let mut column = Column::default();

        for (age, reading) in newest_first.iter().enumerate().rev() {
            let second = self.newest_second.saturating_sub(age as u64);
            let index = second / self.seconds_each;

            if column.index != Some(index) {
                column.pour_into(&mut current);
                column = Column {
                    index: Some(index),
                    ..Column::default()
                };
            }

            if let Some(y) = height_of(reading) {
                column.take([self.place_of(age), y]);
            } else {
                column.pour_into(&mut current);
                end_a_stroke(&mut current, &mut strokes);
            }
        }

        column.pour_into(&mut current);
        end_a_stroke(&mut current, &mut strokes);
        strokes
    }
}

#[derive(Default)]
struct Column {
    index: Option<u64>,
    highest: Option<[f64; 2]>,
    lowest: Option<[f64; 2]>,
}

impl Column {
    fn take(&mut self, point: [f64; 2]) {
        if self.highest.is_none_or(|highest| point[1] <= highest[1]) {
            self.highest = Some(point);
        }

        if self.lowest.is_none_or(|lowest| point[1] > lowest[1]) {
            self.lowest = Some(point);
        }
    }

    fn pour_into(&mut self, stroke: &mut Stroke) {
        let (Some(one), Some(other)) = (self.highest.take(), self.lowest.take()) else {
            return;
        };

        let (first, last) = if one[0] <= other[0] {
            (one, other)
        } else {
            (other, one)
        };

        let is_another = last[0] > first[0] || (last[1] - first[1]).abs() > f64::EPSILON;

        extend(stroke, first);

        if is_another {
            extend(stroke, last);
        }
    }
}

fn extend(stroke: &mut Stroke, point: [f64; 2]) {
    let is_level = |points: &[[f64; 2]]| {
        points
            .iter()
            .all(|known| (known[1] - point[1]).abs() < f64::EPSILON)
    };

    if stroke.len() >= 2 && is_level(&stroke[stroke.len() - 2..]) {
        stroke.pop();
    }

    stroke.push(point);
}

fn end_a_stroke(current: &mut Stroke, strokes: &mut Vec<Stroke>) {
    if let [[x, y]] = current[..] {
        *current = vec![[x - HALF_A_DOT, y], [x + HALF_A_DOT, y]];
    }

    if !current.is_empty() {
        strokes.push(std::mem::take(current));
    }
}

fn moments(plot: Plot, is_old: bool) -> Vec<Mark> {
    let minutes = plot.span.as_secs_f64() / MINUTE;
    let most = (plot.width / ROOM_FOR_A_MOMENT).floor().max(1.0);

    let step = MINUTE_STEPS
        .into_iter()
        .find(|step| minutes / f64::from(*step) <= most)
        .unwrap_or(MINUTE_STEPS[MINUTE_STEPS.len() - 1]);

    (0..)
        .step_by(step as usize)
        .take_while(|ago: &u32| f64::from(*ago) <= minutes)
        .map(|ago| Mark {
            at: rounded((1.0 - f64::from(ago) / minutes) * plot.width),
            label: match ago {
                0 if is_old => "last".to_owned(),
                0 => "now".to_owned(),
                ago => format!("{ago} min"),
            },
        })
        .collect()
}

fn spread_the_names(lines: &mut [ChartLine], height: f64) {
    let margin = ROOM_FOR_A_NAME / 2.0;
    let mut order: Vec<_> = (0..lines.len()).collect();

    order.sort_by(|left, right| lines[*left].name_at.total_cmp(&lines[*right].name_at));

    let mut free_from = margin;

    for &index in &order {
        let at = lines[index].name_at.max(free_from);

        lines[index].name_at = at;
        free_from = at + ROOM_FOR_A_NAME;
    }

    let mut free_to = height - margin;

    for &index in order.iter().rev() {
        let at = lines[index].name_at.min(free_to);

        lines[index].name_at = rounded(at);
        free_to = at - ROOM_FOR_A_NAME;
    }
}

fn rounded(place: f64) -> f64 {
    (place * 10.0).round() / 10.0
}

#[cfg(test)]
mod tests;
