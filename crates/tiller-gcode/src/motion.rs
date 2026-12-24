use std::{array, f64::consts::TAU};

pub const FARTHEST: f64 = 1e7;
const LEAST_EXTRUSION: f64 = 1e-9;
const EXTRUDER: usize = 3;
const AXES: [[f64; 2]; 4] = [[1.0, 0.0], [0.0, 1.0], [-1.0, 0.0], [0.0, -1.0]];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Command<'a> {
    pub letter: u8,
    pub number: u32,
    pub words: Words<'a>,
}

impl<'a> Command<'a> {
    pub fn parse(line: &'a [u8]) -> Option<Self> {
        let code = line.split(|byte| *byte == b';').next()?;
        let mut words = Words(code);

        let mut first = words.next()?;

        if first.0 == b'N' {
            first = words.next()?;
        }

        let (letter, number) = (first.0, first.1?);
        let is_whole = number.fract() == 0.0 && (0.0..10_000.0).contains(&number);

        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        (matches!(letter, b'G' | b'M' | b'T') && is_whole).then_some(Self {
            letter,
            number: number as u32,
            words,
        })
    }

    pub fn value(&self, letter: u8) -> Option<f64> {
        self.words
            .clone()
            .filter(|word| word.0 == letter)
            .find_map(|word| word.1)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Words<'a>(&'a [u8]);

impl Iterator for Words<'_> {
    type Item = (u8, Option<f64>);

    fn next(&mut self) -> Option<Self::Item> {
        let (letter, rest) = self.0.trim_ascii_start().split_first()?;

        if !letter.is_ascii_alphabetic() {
            self.0 = &[];
            return None;
        }

        let length = rest
            .iter()
            .take_while(|byte| byte.is_ascii_digit() || matches!(byte, b'.' | b'-' | b'+'))
            .count();
        let (digits, rest) = rest.split_at(length);

        self.0 = rest;

        let value = str::from_utf8(digits)
            .ok()
            .and_then(|digits| digits.parse().ok())
            .filter(|value: &f64| value.abs() <= FARTHEST);

        Some((letter.to_ascii_uppercase(), value))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arc {
    pub centre: [f64; 2],
    pub clockwise: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moved {
    pub from: [Option<f64>; 3],
    pub to: [Option<f64>; 3],
    pub extruded: f64,
    pub arc: Option<Arc>,
}

impl Moved {
    pub fn extrudes(&self) -> bool {
        self.extruded > LEAST_EXTRUSION
    }

    pub fn is_over_the_bed(&self) -> bool {
        self.arc.is_some() || self.from[..2] != self.to[..2]
    }

    fn stroke(self) -> Option<Stroke> {
        let on_the_bed = |[x, y, _]: [Option<f64>; 3]| Some([x?, y?]);

        let to = on_the_bed(self.to)?;

        (self.extrudes() && self.is_over_the_bed()).then_some(Stroke {
            from: on_the_bed(self.from),
            to,
            height: self.to[2],
            arc: self.arc,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    from: Option<[f64; 2]>,
    pub to: [f64; 2],
    pub height: Option<f64>,
    arc: Option<Arc>,
}

impl Stroke {
    pub fn straight(from: Option<[f64; 2]>, to: [f64; 2]) -> Self {
        Self {
            from,
            to,
            height: None,
            arc: None,
        }
    }

    pub fn around(from: [f64; 2], to: [f64; 2], offset: [f64; 2], clockwise: bool) -> Self {
        Self {
            arc: Some(Arc {
                centre: array::from_fn(|axis| from[axis] + offset[axis]),
                clockwise,
            }),
            ..Self::straight(Some(from), to)
        }
    }

    pub fn extremes(&self) -> impl Iterator<Item = [f64; 2]> {
        let bulges = AXES
            .into_iter()
            .filter_map(|direction| self.bulge(direction));

        self.ends().chain(bulges)
    }

    pub fn ends(&self) -> impl Iterator<Item = [f64; 2]> {
        self.from.into_iter().chain([self.to])
    }

    pub fn is_an_arc(&self) -> bool {
        self.arc.is_some()
    }

    pub fn midpoint(&self) -> Option<[f64; 2]> {
        let from = self.from.filter(|_| !self.is_an_arc())?;

        Some([
            f64::midpoint(from[0], self.to[0]),
            f64::midpoint(from[1], self.to[1]),
        ])
    }

    pub fn bulge(&self, [x, y]: [f64; 2]) -> Option<[f64; 2]> {
        let turn = self.turn()?;

        ((y.atan2(x) - turn.start).rem_euclid(TAU) <= turn.sweep).then_some([
            turn.centre[0] + turn.radius * x,
            turn.centre[1] + turn.radius * y,
        ])
    }

    pub fn length(&self) -> Option<f64> {
        if let Some(turn) = self.turn() {
            return Some(turn.radius * turn.sweep);
        }

        let from = self.from?;

        Some((self.to[0] - from[0]).hypot(self.to[1] - from[1]))
    }

    fn turn(&self) -> Option<Turn> {
        let (from, arc) = self.from.zip(self.arc)?;

        let angle_of = |point: [f64; 2]| (point[1] - arc.centre[1]).atan2(point[0] - arc.centre[0]);
        let radius = (from[0] - arc.centre[0]).hypot(from[1] - arc.centre[1]);

        let (start, end) = if arc.clockwise {
            (angle_of(self.to), angle_of(from))
        } else {
            (angle_of(from), angle_of(self.to))
        };

        let sweep = match (end - start).rem_euclid(TAU) {
            0.0 => TAU,
            sweep => sweep,
        };

        Some(Turn {
            centre: arc.centre,
            radius,
            start,
            sweep,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Turn {
    centre: [f64; 2],
    radius: f64,
    start: f64,
    sweep: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Plane {
    Bed,
    Upright,
}

#[derive(Clone, Debug)]
pub struct Motion {
    position: [Option<f64>; 4],
    base: [f64; 4],
    absolute: bool,
    absolute_extruder: bool,
    plane: Plane,
}

impl Default for Motion {
    fn default() -> Self {
        Self {
            position: [None, None, None, Some(0.0)],
            base: [0.0; 4],
            absolute: true,
            absolute_extruder: true,
            plane: Plane::Bed,
        }
    }
}

impl Motion {
    pub fn lose_position(&mut self) {
        self.position = [None; 4];
    }

    pub fn apply(&mut self, command: &Command) -> Option<Stroke> {
        self.follow(command)?.stroke()
    }

    pub fn follow(&mut self, command: &Command) -> Option<Moved> {
        match (command.letter, command.number) {
            (b'G', 0 | 1) => return Some(self.travel(command, None)),
            (b'G', 2) => return Some(self.travel(command, Some(true))),
            (b'G', 3) => return Some(self.travel(command, Some(false))),
            (b'G', 17) => self.plane = Plane::Bed,
            (b'G', 18 | 19) => self.plane = Plane::Upright,
            (b'G', 28) => self.home(command),
            (b'G', 90) => self.absolute = true,
            (b'G', 91) => self.absolute = false,
            (b'G', 92) => self.rebase(command),
            (b'M', 82) => self.absolute_extruder = true,
            (b'M', 83) => self.absolute_extruder = false,
            _ => {}
        }

        None
    }

    fn travel(&mut self, command: &Command, clockwise: Option<bool>) -> Moved {
        let from = self.place();
        let mut offset = [None; 2];
        let mut extruded = 0.0;

        for (letter, value) in command.words.clone() {
            let Some(value) = value else { continue };

            match letter {
                b'I' => offset[0] = Some(value),
                b'J' => offset[1] = Some(value),
                _ => {}
            }

            let Some(axis) = axis(letter) else { continue };
            let is_absolute = self.absolute && (axis != EXTRUDER || self.absolute_extruder);
            let before = self.position[axis];

            let after = if is_absolute {
                Some(value + self.base[axis])
            } else {
                before.map(|before| before + value)
            };

            if axis == EXTRUDER {
                extruded = match (is_absolute, before, after) {
                    (false, _, _) => value,
                    (true, Some(before), Some(after)) => after - before,
                    _ => 0.0,
                };
            }

            self.position[axis] = after;
        }

        let is_turning = clockwise.is_some() && offset.iter().any(Option::is_some);

        let arc = from[0]
            .zip(from[1])
            .filter(|_| is_turning && self.plane == Plane::Bed)
            .zip(clockwise)
            .map(|((x, y), clockwise)| Arc {
                centre: [x + offset[0].unwrap_or(0.0), y + offset[1].unwrap_or(0.0)],
                clockwise,
            });

        Moved {
            from,
            to: self.place(),
            extruded,
            arc,
        }
    }

    fn place(&self) -> [Option<f64>; 3] {
        [self.position[0], self.position[1], self.position[2]]
    }

    fn home(&mut self, command: &Command) {
        let named = command
            .words
            .clone()
            .filter_map(|word| axis(word.0).filter(|axis| *axis != EXTRUDER))
            .fold([false; 3], |mut named, axis| {
                named[axis] = true;
                named
            });
        let homes_all = named == [false; 3];

        for (position, is_named) in self.position.iter_mut().zip(named) {
            if homes_all || is_named {
                *position = None;
            }
        }
    }

    fn rebase(&mut self, command: &Command) {
        let mut names_an_axis = false;

        for (letter, value) in command.words.clone() {
            let (Some(axis), Some(value)) = (axis(letter), value) else {
                continue;
            };

            let position = *self.position[axis].get_or_insert(self.base[axis] + value);

            self.base[axis] = position - value;
            names_an_axis = true;
        }

        if !names_an_axis {
            for (base, position) in self.base.iter_mut().zip(self.position) {
                *base = position.unwrap_or(*base);
            }
        }
    }
}

fn axis(letter: u8) -> Option<usize> {
    b"XYZE".iter().position(|axis| *axis == letter)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Bounds;

    fn bounds(gcode: &str) -> Option<([f64; 2], [f64; 2])> {
        let mut motion = Motion::default();

        let strokes: Vec<Stroke> = gcode
            .lines()
            .filter_map(|line| motion.apply(&Command::parse(line.as_bytes())?))
            .collect();

        Bounds::around(strokes.iter().flat_map(Stroke::extremes)).map(|bounds| {
            let tidy = |point: [f64; 2]| point.map(|value| (value * 1e6).round() / 1e6 + 0.0);

            (tidy(bounds.minimum), tidy(bounds.maximum))
        })
    }

    #[test]
    fn only_extruding_moves_count_from_where_they_start() {
        let gcode = "G1 X10 Y10 F3000\nG1 X20 Y15 E1\nG1 X200 Y200\nG1 E5\nG1 X0 Y0 E4";

        assert_eq!(bounds(gcode), Some(([10.0, 10.0], [20.0, 15.0])));
    }

    #[test]
    fn relative_moves_and_relative_extrusion_add_up() {
        let gcode = "M83\nG1 X10 Y10\nG91\nG1 X5 E.5\nG1 Y-3 E.5\nG90\nG1 X10 Y12 E.5";

        assert_eq!(bounds(gcode), Some(([10.0, 7.0], [15.0, 12.0])));
    }

    #[test]
    fn a_new_origin_moves_what_follows() {
        let gcode = "G1 X10 Y10 E1\nG92 X0 Y0 E0\nG1 X5 Y5 E1\nG1 X1 Y1 E0.5";

        assert_eq!(bounds(gcode), Some(([10.0, 10.0], [15.0, 15.0])));
    }

    #[test]
    fn arcs_reach_past_their_ends() {
        let over_the_top = "M83\nG1 X0 Y0\nG2 X10 Y0 I5 J0 E1";
        let under = "M83\nG1 X0 Y0\nG3 X10 Y0 I5 J0 E1";
        let circle = "M83\nG1 X0 Y0\nG2 I5 E1";

        assert_eq!(bounds(over_the_top), Some(([0.0, 0.0], [10.0, 5.0])));
        assert_eq!(bounds(under), Some(([0.0, -5.0], [10.0, 0.0])));
        assert_eq!(bounds(circle), Some(([0.0, -5.0], [10.0, 5.0])));
    }

    #[test]
    fn homing_forgets_where_the_nozzle_was() {
        let gcode = "M83\nG1 X10 Y10\nG28 X\nG1 Y20 E1\nG1 X5 Y5 E1";

        assert_eq!(bounds(gcode), Some(([5.0, 5.0], [5.0, 5.0])));
    }

    #[test]
    fn words_need_no_spaces_and_nonsense_is_no_command() {
        let packed = Command::parse(b"N7 g1x10Y-2.5E.4;X99").unwrap();

        assert_eq!((packed.letter, packed.number), (b'G', 1));
        assert_eq!(packed.value(b'X'), Some(10.0));
        assert_eq!(packed.value(b'Y'), Some(-2.5));

        for line in ["PRINT_START BED=60", "G", "G92.1 E0", "; G1", "", "T-1"] {
            assert_eq!(Command::parse(line.as_bytes()), None, "{line}");
        }

        assert_eq!(Command::parse(b"G1 X1e99").unwrap().value(b'X'), Some(1.0));
        assert_eq!(Command::parse(b"G1 X99999999").unwrap().value(b'X'), None);
    }
}
