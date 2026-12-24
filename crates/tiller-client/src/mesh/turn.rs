use super::heights::signed;

const DEGREES_FOR_A_PIXEL: f64 = 0.4;
const NUDGE_AROUND: f64 = 15.0;
const NUDGE_OVER: f64 = 10.0;
const FLATTEST: f64 = 10.0;
const STEEPEST: f64 = 90.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turn {
    around: f64,
    over: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nudge {
    Left,
    Right,
    Higher,
    Lower,
}

impl Nudge {
    pub const ALL: [Self; 4] = [Self::Left, Self::Right, Self::Higher, Self::Lower];

    pub fn label(self) -> &'static str {
        match self {
            Self::Left => "Turn left",
            Self::Right => "Turn right",
            Self::Higher => "Look from higher up",
            Self::Lower => "Look from lower down",
        }
    }
}

impl Turn {
    pub const FIRST: Self = Self {
        around: 30.0,
        over: 35.0,
    };
    pub const FROM_ABOVE: Self = Self {
        around: 0.0,
        over: STEEPEST,
    };
    pub const BACK: &str = "First view";

    #[must_use]
    pub fn dragged(self, [right, down]: [f64; 2]) -> Self {
        Self::to(
            right.mul_add(DEGREES_FOR_A_PIXEL, self.around),
            down.mul_add(DEGREES_FOR_A_PIXEL, self.over),
        )
    }

    #[must_use]
    pub fn nudged(self, nudge: Nudge) -> Self {
        let Self { around, over } = self;

        match nudge {
            Nudge::Left => Self::to(around - NUDGE_AROUND, over),
            Nudge::Right => Self::to(around + NUDGE_AROUND, over),
            Nudge::Higher => Self::to(around, over + NUDGE_OVER),
            Nudge::Lower => Self::to(around, over - NUDGE_OVER),
        }
    }

    pub fn in_words(self) -> String {
        const SIDES: [(f64, &str); 9] = [
            (-180.0, "back"),
            (-135.0, "back right"),
            (-90.0, "right"),
            (-45.0, "front right"),
            (0.0, "front"),
            (45.0, "front left"),
            (90.0, "left"),
            (135.0, "back left"),
            (180.0, "back"),
        ];

        if self.over >= STEEPEST {
            return "Seen from above".to_owned();
        }

        let side = SIDES
            .into_iter()
            .min_by(|one, other| {
                let distance = |side: &(f64, &str)| (side.0 - self.around).abs();

                distance(one).total_cmp(&distance(other))
            })
            .map_or("front", |(_, side)| side);

        format!(
            "Seen from the {side}, {}° up",
            signed(self.over, 0).trim_start_matches('+')
        )
    }

    pub(crate) fn seen(self, [x, y, z]: [f64; 3]) -> [f64; 3] {
        let (sine, cosine) = self.around.to_radians().sin_cos();
        let (rise, reach) = self.over.to_radians().sin_cos();

        let right = x.mul_add(cosine, -(y * sine));
        let away = x.mul_add(sine, y * cosine);

        [right, -(away.mul_add(rise, z * reach)), away]
    }

    pub(crate) fn stretch(self, radius: f64, height: f64) -> f64 {
        let (rise, reach) = self.over.to_radians().sin_cos();

        radius.mul_add(rise, height * reach)
    }

    fn to(around: f64, over: f64) -> Self {
        let around = (around + 180.0).rem_euclid(360.0) - 180.0;

        Self {
            around,
            over: over.clamp(FLATTEST, STEEPEST),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_front_follows_the_pointer_that_drags_it() {
        let front = [0.0, -100.0, 0.0];
        let first = Turn::FIRST;

        let to_the_right = first.dragged([20.0, 0.0]).seen(front);
        let down = first.dragged([0.0, 20.0]).seen(front);

        assert!(to_the_right[0] > first.seen(front)[0]);
        assert!(down[1] > first.seen(front)[1]);
    }

    #[test]
    fn it_goes_round_without_an_end_and_never_below_the_bed() {
        let round = (0..24).fold(Turn::FIRST, |turn, _| turn.nudged(Nudge::Left));
        let under = Turn::FIRST.dragged([0.0, -10_000.0]);
        let above = Turn::FIRST.dragged([0.0, 10_000.0]);

        assert!((round.around - Turn::FIRST.around).abs() < 1e-9);
        assert!((under.over - FLATTEST).abs() < 1e-9);
        assert_eq!(above.in_words(), "Seen from above");
    }

    #[test]
    fn the_side_somebody_looks_from_has_a_name() {
        assert_eq!(Turn::FIRST.in_words(), "Seen from the front left, 35° up");
        assert_eq!(
            Turn::to(0.0, 35.0).in_words(),
            "Seen from the front, 35° up"
        );
        assert_eq!(
            Turn::to(-90.0, 45.0).in_words(),
            "Seen from the right, 45° up"
        );
        assert_eq!(
            Turn::to(175.0, 45.0).in_words(),
            "Seen from the back, 45° up"
        );
    }

    #[test]
    fn from_the_front_right_is_right_and_up_is_up() {
        let turn = Turn::to(0.0, 35.0);

        assert!(turn.seen([10.0, 0.0, 0.0])[0] > 0.0);
        assert!(turn.seen([0.0, 10.0, 0.0])[1] < 0.0);
        assert!(turn.seen([0.0, 0.0, 10.0])[1] < 0.0);
        assert!(turn.seen([0.0, 10.0, 0.0])[2] > turn.seen([0.0, -10.0, 0.0])[2]);
    }
}
