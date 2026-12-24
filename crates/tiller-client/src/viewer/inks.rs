use tiller_gcode::{LineKind, Step, Tally};

use super::LegendKey;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub struct Hue(pub u32);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Colouring {
    #[default]
    Feature,
    Speed,
    Tool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewerInks {
    pub paper: Hue,
    pub bed: Hue,
    pub below: Hue,
    pub moves: Hue,
    pub nozzle: Hue,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct SpeedRanges {
    from: f64,
    step: f64,
    count: usize,
}

const SPEEDS: [Hue; 8] = [
    Hue(0x0070_62d5),
    Hue(0x0040_73d4),
    Hue(0x0001_87b2),
    Hue(0x000f_958f),
    Hue(0x0036_a046),
    Hue(0x00a1_8f14),
    Hue(0x00d0_750b),
    Hue(0x00de_3c37),
];
const TOOLS: [Hue; 8] = [
    Hue(0x00e4_6703),
    Hue(0x0037_73e9),
    Hue(0x002b_a040),
    Hue(0x00d8_61aa),
    Hue(0x00a4_8c25),
    Hue(0x00a1_54d9),
    Hue(0x0014_99b2),
    Hue(0x00e3_2732),
];
const KINDS: [Hue; LineKind::ALL.len()] = [
    Hue(0x00e4_6703),
    Hue(0x00a4_8c25),
    Hue(0x0037_73e9),
    Hue(0x00e3_2732),
    Hue(0x00a1_54d9),
    Hue(0x00b1_6950),
    Hue(0x002b_a040),
    Hue(0x0014_99b2),
    Hue(0x00d8_61aa),
    Hue(0x001e_8681),
    Hue(0x0082_8282),
];
const ROUND_STEPS: [f64; 10] = [1.0, 2.0, 5.0, 10.0, 20.0, 25.0, 50.0, 100.0, 200.0, 500.0];

const SEEN_THROUGH: f64 = 0.35;

pub const PAINTED_HUES: [&[Hue]; 3] = [&KINDS, &SPEEDS, &TOOLS];

impl Hue {
    #[allow(clippy::cast_possible_truncation)]
    pub(super) fn channels(self) -> [u8; 3] {
        [16, 8, 0].map(|shift| (self.0 >> shift) as u8)
    }

    #[must_use]
    pub fn towards(self, other: Self, share: f64) -> Self {
        let (from, to) = (self.channels(), other.channels());

        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let mixed = std::array::from_fn::<u32, 3, _>(|channel| {
            let (from, to) = (f64::from(from[channel]), f64::from(to[channel]));

            (to - from).mul_add(share.clamp(0.0, 1.0), from).round() as u32
        });

        Self(mixed.into_iter().fold(0, |all, channel| all << 8 | channel))
    }

    pub fn css(self) -> String {
        format!("#{:06x}", self.0)
    }

    pub fn from_css(words: &str) -> Option<Self> {
        words
            .trim()
            .strip_prefix('#')
            .filter(|digits| digits.len() == 6)
            .and_then(|digits| u32::from_str_radix(digits, 16).ok())
            .map(Self)
    }
}

impl ViewerInks {
    pub fn on(paper: Hue, border: Hue, muted: Hue, text: Hue) -> Self {
        Self {
            paper,
            bed: border,
            below: paper.towards(muted, SEEN_THROUGH),
            moves: muted,
            nozzle: text,
        }
    }
}

impl Colouring {
    pub const LABEL: &str = "Colours tell";
    pub const ALL: [Self; 3] = [Self::Feature, Self::Speed, Self::Tool];
    pub const NAMES: [&str; 3] = ["Kind of line", "Speed", "Tool"];

    pub(super) fn key(self, step: &Step, speeds: SpeedRanges) -> LegendKey {
        match self {
            Self::Feature => LegendKey::Kind(step.kind),
            Self::Speed => LegendKey::Speed(speeds.range_of(step.speed)),
            Self::Tool => LegendKey::Tool(step.tool),
        }
    }
}

impl LegendKey {
    pub(super) fn hue(self) -> Hue {
        match self {
            Self::Kind(kind) => KINDS[kind as usize],
            Self::Speed(range) => SPEEDS[range.min(SPEEDS.len() - 1)],
            Self::Tool(tool) => TOOLS[usize::from(tool) % TOOLS.len()],
        }
    }
}

impl SpeedRanges {
    pub fn of(tally: &Tally) -> Self {
        let (slowest, fastest) = tally
            .speeds()
            .fold((f64::MAX, 0.0_f64), |(slowest, fastest), (speed, _)| {
                (slowest.min(speed), fastest.max(speed))
            });

        if slowest > fastest {
            return Self::default();
        }

        ROUND_STEPS
            .into_iter()
            .map(|step| Self::in_steps_of(step, slowest, fastest))
            .find(|ranges| ranges.count <= SPEEDS.len())
            .unwrap_or_else(|| {
                Self::in_steps_of(ROUND_STEPS[ROUND_STEPS.len() - 1], slowest, fastest)
            })
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn in_steps_of(step: f64, slowest: f64, fastest: f64) -> Self {
        let from = (slowest / step).floor() * step;

        Self {
            from,
            step,
            count: ((fastest - from) / step).floor() as usize + 1,
        }
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn range_of(self, speed: f64) -> usize {
        if self.count == 0 {
            return 0;
        }

        (((speed - self.from) / self.step).max(0.0) as usize).min(self.count.min(SPEEDS.len()) - 1)
    }

    #[allow(clippy::cast_precision_loss)]
    pub fn name(self, range: usize) -> String {
        let from = self.step.mul_add(range as f64, self.from);

        format!("{from:.0} to {:.0} mm/s", from + self.step)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speeds_fall_into_eight_round_ranges_at_most() {
        for (slowest, fastest, first, count) in [
            (30.0, 200.0, "25 to 50 mm/s", 8),
            (20.0, 20.0, "20 to 21 mm/s", 1),
            (5.0, 1000.0, "0 to 200 mm/s", 6),
        ] {
            let ranges = ROUND_STEPS
                .into_iter()
                .map(|step| SpeedRanges::in_steps_of(step, slowest, fastest))
                .find(|ranges| ranges.count <= SPEEDS.len())
                .unwrap();

            assert_eq!(ranges.name(0), first);
            assert_eq!(ranges.count, count);
            assert_eq!(ranges.range_of(slowest), 0);
            assert_eq!(ranges.range_of(fastest), count - 1);
            assert_eq!(ranges.range_of(1e9), count - 1);
        }
    }

    #[test]
    fn no_two_kinds_of_line_and_no_two_tools_share_a_colour() {
        for hues in PAINTED_HUES {
            let apart: std::collections::HashSet<_> = hues.iter().collect();

            assert_eq!(apart.len(), hues.len());
        }
    }

    #[test]
    fn a_hue_goes_all_the_way_towards_another() {
        let (from, to) = (Hue(0x0010_2030), Hue(0x00f0_0010));

        assert_eq!(from.towards(to, 0.0), from);
        assert_eq!(from.towards(to, 1.0), to);
        assert_eq!(from.towards(to, 0.5), Hue(0x0080_1020));
        assert_eq!(from.css(), "#102030");
        assert_eq!(Hue::from_css(" #102030"), Some(from));
        assert_eq!(Hue::from_css("rgb(1 2 3)"), None);
    }
}
