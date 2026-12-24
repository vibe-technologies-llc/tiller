use super::piece::{Pen, Piece, RawStep, Spot, in_microns};

const MOST_PASSED_OVER: usize = 24;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Simplified {
    pub joined_within: Option<f64>,
    pub joins_travels: bool,
    pub ends_early: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grain {
    within: f64,
    joins_travels: bool,
    speeds_apart: u32,
}

const fn grain(within: f64, joins_travels: bool, speeds_apart: u32) -> Grain {
    Grain {
        within,
        joins_travels,
        speeds_apart,
    }
}

pub const GRAINS: [Grain; 7] = [
    grain(0.01, false, 60),
    grain(0.03, false, 60),
    grain(0.08, false, 300),
    grain(0.2, true, 600),
    grain(0.4, true, 1200),
    grain(0.8, true, 3000),
    grain(1.6, true, 6000),
];

struct Run {
    from: Spot,
    passed: Vec<Spot>,
    last: RawStep,
}

impl Grain {
    pub fn simplified(self) -> Simplified {
        Simplified {
            joined_within: Some(self.within),
            joins_travels: self.joins_travels,
            ends_early: false,
        }
    }

    pub fn thin(self, piece: &Piece) -> Piece {
        let mut pen = Pen::standing_at(piece.begins());
        let mut run: Option<Run> = None;

        for mut step in piece.raw_steps() {
            step.stand.look.millimetres_a_minute =
                self.rounded(step.stand.look.millimetres_a_minute);

            run = Some(match run.take() {
                Some(run) if self.goes_on(&run, &step) => run.passing_over(step),

                Some(run) => {
                    pen.step(run.last.stand, run.last.prints);
                    Run::from(step)
                }

                None => Run::from(step),
            });
        }

        if let Some(run) = run {
            pen.step(run.last.stand, run.last.prints);
        }

        pen.lift()
    }

    fn rounded(self, speed: u32) -> u32 {
        speed
            .saturating_add(self.speeds_apart / 2)
            .checked_div(self.speeds_apart)
            .map_or(speed, |times| times.max(1) * self.speeds_apart)
    }

    fn goes_on(self, run: &Run, step: &RawStep) -> bool {
        if run.last.prints != step.prints {
            return false;
        }

        if !step.prints && self.joins_travels {
            return true;
        }

        let is_the_same = run.last.stand.look == step.stand.look || !step.prints;

        is_the_same
            && run.passed.len() < MOST_PASSED_OVER
            && run
                .passed
                .iter()
                .chain([&run.last.stand.at])
                .all(|spot| self.is_beside(*spot, run.from, step.stand.at))
    }

    #[allow(clippy::cast_precision_loss)]
    fn is_beside(self, spot: Spot, from: Spot, to: Spot) -> bool {
        let between = |end: Spot| -> [f64; 3] {
            std::array::from_fn(|axis| end[axis].wrapping_sub(from[axis]) as f64)
        };
        let dot = |one: [f64; 3], other: [f64; 3]| {
            one.iter()
                .zip(other)
                .map(|(one, other)| one * other)
                .sum::<f64>()
        };

        let (way, off) = (between(to), between(spot));
        let length = dot(way, way);

        let share = if length > 0.0 {
            (dot(way, off) / length).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let apart: [f64; 3] = std::array::from_fn(|axis| way[axis].mul_add(-share, off[axis]));
        let reach = in_microns(self.within) as f64;

        dot(apart, apart) <= reach * reach
    }
}

impl From<RawStep> for Run {
    fn from(step: RawStep) -> Self {
        Self {
            from: step.from,
            passed: Vec::new(),
            last: step,
        }
    }
}

impl Run {
    fn passing_over(mut self, step: RawStep) -> Self {
        if step.prints || self.passed.len() < MOST_PASSED_OVER {
            self.passed.push(self.last.stand.at);
        }

        self.last = step;
        self
    }
}
