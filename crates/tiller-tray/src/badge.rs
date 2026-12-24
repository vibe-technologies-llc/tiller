use std::f32::consts::TAU;

const SAMPLES: u8 = 4;
const RING_OUTSIDE: f32 = 0.98;
const RING_INSIDE: f32 = 0.72;
const TRACK: f32 = 0.35;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pigment {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Nozzle,
    Bars,
    Alarm,
    Nothing,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Badge {
    pub percent: Option<u8>,
    pub mark: Mark,
    pub ground: Pigment,
    pub ink: Pigment,
    pub arc: Pigment,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Painted {
    InColour,
    AsAnOutline,
}

#[derive(Clone, Copy, Default)]
struct Sum {
    red: f32,
    green: f32,
    blue: f32,
    opacity: f32,
}

impl Sum {
    fn add(&mut self, pigment: Pigment, opacity: f32) {
        self.red += f32::from(pigment.red) * opacity;
        self.green += f32::from(pigment.green) * opacity;
        self.blue += f32::from(pigment.blue) * opacity;
        self.opacity += opacity;
    }

    fn pixel(self) -> [u8; 4] {
        if self.opacity <= 0.0 {
            return [0; 4];
        }

        let samples = f32::from(SAMPLES) * f32::from(SAMPLES);

        [
            byte(self.red / self.opacity),
            byte(self.green / self.opacity),
            byte(self.blue / self.opacity),
            byte(self.opacity / samples * 255.0),
        ]
    }
}

impl Badge {
    pub fn paint(&self, side: u8, how: Painted) -> Vec<u8> {
        let mut rgba = Vec::with_capacity(usize::from(side) * usize::from(side) * 4);

        for row in 0..side {
            for column in 0..side {
                let mut sum = Sum::default();

                for down in 0..SAMPLES {
                    for across in 0..SAMPLES {
                        let x = place(column, across, side);
                        let y = place(row, down, side);

                        if let Some((pigment, opacity)) = self.at(x, y, how) {
                            sum.add(pigment, opacity);
                        }
                    }
                }

                rgba.extend(sum.pixel());
            }
        }

        rgba
    }

    fn at(&self, x: f32, y: f32, how: Painted) -> Option<(Pigment, f32)> {
        let far = x.hypot(y);

        if far > RING_OUTSIDE {
            return None;
        }

        if far >= RING_INSIDE {
            let turned = (x.atan2(-y) / TAU).rem_euclid(1.0);
            let is_done = self
                .percent
                .is_some_and(|percent| turned * 100.0 < f32::from(percent));

            return Some(match (is_done, how) {
                (true, _) => (self.arc, 1.0),
                (false, Painted::InColour) => (between(self.ground, self.ink), 1.0),
                (false, Painted::AsAnOutline) => (self.ink, TRACK),
            });
        }

        if self.mark.covers(x, y) {
            return Some((self.ink, 1.0));
        }

        match how {
            Painted::InColour => Some((self.ground, 1.0)),
            Painted::AsAnOutline => None,
        }
    }
}

impl Mark {
    fn covers(self, x: f32, y: f32) -> bool {
        match self {
            Self::Nothing => false,
            Self::Bars => (0.12..=0.36).contains(&x.abs()) && y.abs() <= 0.4,

            Self::Alarm => {
                x.abs() <= 0.13 && ((-0.48..=0.12).contains(&y) || (0.26..=0.5).contains(&y))
            }

            Self::Nozzle => {
                let is_block = x.abs() <= 0.4 && (-0.42..=0.0).contains(&y);
                let is_tip = (0.0..=0.45).contains(&y) && x.abs() <= 0.4 - y * 0.62;

                is_block || is_tip
            }
        }
    }
}

fn place(pixel: u8, sample: u8, side: u8) -> f32 {
    let within = (f32::from(sample) + 0.5) / f32::from(SAMPLES);

    (f32::from(pixel) + within) / f32::from(side) * 2.0 - 1.0
}

fn between(ground: Pigment, ink: Pigment) -> Pigment {
    let mixed =
        |ground: u8, ink: u8| byte(f32::from(ground) * (1.0 - TRACK) + f32::from(ink) * TRACK);

    Pigment {
        red: mixed(ground.red, ink.red),
        green: mixed(ground.green, ink.green),
        blue: mixed(ground.blue, ink.blue),
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn byte(value: f32) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    const GROUND: Pigment = Pigment {
        red: 10,
        green: 10,
        blue: 10,
    };
    const INK: Pigment = Pigment {
        red: 250,
        green: 250,
        blue: 250,
    };
    const ARC: Pigment = Pigment {
        red: 0,
        green: 120,
        blue: 255,
    };
    const SIDE: u8 = 32;

    fn badge(percent: Option<u8>, mark: Mark) -> Badge {
        Badge {
            percent,
            mark,
            ground: GROUND,
            ink: INK,
            arc: ARC,
        }
    }

    fn pixel(rgba: &[u8], column: usize, row: usize) -> [u8; 4] {
        let start = (row * usize::from(SIDE) + column) * 4;

        rgba[start..start + 4].try_into().unwrap()
    }

    #[test]
    fn the_ring_fills_clockwise_from_the_top() {
        let half = badge(Some(50), Mark::Nothing).paint(SIDE, Painted::InColour);

        assert_eq!(pixel(&half, 29, 16), [0, 120, 255, 255]);
        assert_ne!(pixel(&half, 2, 16), [0, 120, 255, 255]);
        assert_eq!(pixel(&half, 16, 16), [10, 10, 10, 255]);
        assert_eq!(pixel(&half, 0, 0)[3], 0);
    }

    #[test]
    fn every_state_has_a_shape_of_its_own_also_without_colour() {
        let marks = [Mark::Nozzle, Mark::Bars, Mark::Alarm, Mark::Nothing];

        let outlines = marks.map(|mark| {
            badge(None, mark)
                .paint(SIDE, Painted::AsAnOutline)
                .chunks(4)
                .map(|pixel| pixel[3])
                .collect::<Vec<_>>()
        });

        for (index, outline) in outlines.iter().enumerate() {
            assert!(!outlines[index + 1..].contains(outline));
        }
    }

    #[test]
    fn progress_shows_in_an_outline_too() {
        let some = badge(Some(25), Mark::Nozzle).paint(SIDE, Painted::AsAnOutline);
        let more = badge(Some(75), Mark::Nozzle).paint(SIDE, Painted::AsAnOutline);

        assert_ne!(
            some.chunks(4).map(|pixel| pixel[3]).collect::<Vec<_>>(),
            more.chunks(4).map(|pixel| pixel[3]).collect::<Vec<_>>()
        );
    }
}
