use super::{BedShape, heights::deviation, real, shape::shown};
use crate::{Figure, Tone, format};

const GOOD: f64 = 0.2;
const FAIR: f64 = 0.4;
const NOTICED: f64 = 0.05;
const MOST_OF_IT: f64 = 0.5;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Grade {
    Good,
    Fair,
    Poor,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Flatness {
    pub grade: Grade,
    pub headline: String,
    pub findings: Vec<String>,
    pub advice: String,
    pub figures: Vec<Figure>,
}

impl Grade {
    pub fn of(range: f64) -> Self {
        let shown = (range * 100.0).round() / 100.0;

        if shown <= GOOD {
            Self::Good
        } else if shown <= FAIR {
            Self::Fair
        } else {
            Self::Poor
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Self::Good => "Good",
            Self::Fair => "Fair",
            Self::Poor => "Poor",
        }
    }

    pub fn tone(self) -> Tone {
        match self {
            Self::Good => Tone::Good,
            Self::Fair => Tone::Warning,
            Self::Poor => Tone::Danger,
        }
    }

    fn advice(self) -> &'static str {
        match self {
            Self::Good => "The mesh evens this out while printing. There is nothing to do.",

            Self::Fair => {
                "The mesh evens this out while printing. A levelled bed would still help the \
                 first layer."
            }

            Self::Poor => {
                "That is much for a mesh to even out. Level the bed first, then measure it again."
            }
        }
    }
}

impl Flatness {
    pub const TITLE: &str = "How flat it is";
    pub const RULE: &str = "Good is up to 0.20 mm between the lowest and the highest point, about \
                            as much as one layer. Fair is up to 0.40 mm, poor is more.";

    pub fn of(shape: &BedShape) -> Option<Self> {
        let (low, lowest) = shape.lowest()?;
        let (high, highest) = shape.highest()?;

        let range = highest - lowest;
        let levelled = range_without_the_slope(shape);
        let grade = Grade::of(range);

        let findings = [(low, lowest), (high, highest)]
            .into_iter()
            .filter(|(_, height)| height.abs() >= NOTICED)
            .map(|(point, height)| {
                format!("The {} is {}.", shape.whereabouts(point), deviation(height))
            })
            .collect::<Vec<_>>();
        let findings = if findings.is_empty() {
            vec!["No point is 0.05 mm away from the rest.".to_owned()]
        } else {
            findings
        };

        let is_mostly_a_slope = grade != Grade::Good && levelled <= range * MOST_OF_IT;
        let advice = if is_mostly_a_slope {
            format!(
                "{} Most of it is a slope: levelled, {} would be left.",
                grade.advice(),
                millimetres(levelled)
            )
        } else {
            grade.advice().to_owned()
        };

        Some(Self {
            grade,
            headline: format!(
                "{}: {} from the lowest to the highest point",
                grade.word(),
                millimetres(range)
            ),
            findings,
            advice,
            figures: figures(shape, levelled),
        })
    }

    pub fn in_words(&self) -> String {
        format!("{}. {}", self.headline, self.findings.join(" "))
    }
}

fn figures(shape: &BedShape, levelled: f64) -> Vec<Figure> {
    let place = |point| {
        let [x, y] = shape.place(point);

        format!("At x {}, y {}", shown(x), shown(y))
    };
    let extreme = |label, found: Option<([usize; 2], f64)>| {
        found.map(|(point, height)| Figure {
            label,
            value: deviation(height),
            note: place(point),
        })
    };
    let ends = |coordinates: &[f64]| {
        let first = coordinates.first().copied().unwrap_or_default();
        let last = coordinates.last().copied().unwrap_or_default();

        format!("{} to {}", shown(first), shown(last))
    };

    let lowest = extreme("Lowest", shape.lowest());
    let highest = extreme("Highest", shape.highest());
    let rest = [
        Figure {
            label: "Once levelled",
            value: millimetres(levelled),
            note: "What stays without the slope".to_owned(),
        },
        Figure {
            label: "Points",
            value: if shape.is_round {
                shape.points().count().to_string()
            } else {
                format!("{} × {}", shape.columns(), shape.rows())
            },
            note: format!("x {}, y {}", ends(&shape.across), ends(&shape.along)),
        },
        Figure {
            label: "Middle height",
            value: format::offset(shape.middle),
            note: "From Klipper's zero. Low and high are told from here".to_owned(),
        },
    ];

    lowest.into_iter().chain(highest).chain(rest).collect()
}

pub(super) fn millimetres(length: f64) -> String {
    format!("{} mm", format::fixed(length, 2))
}

fn range_without_the_slope(shape: &BedShape) -> f64 {
    let points: Vec<[f64; 3]> = shape
        .points()
        .map(|(point, height)| {
            let [x, y] = shape.place(point);

            [x, y, height]
        })
        .collect();
    let count = real(points.len());

    let mean: [f64; 3] =
        std::array::from_fn(|axis| points.iter().map(|point| point[axis]).sum::<f64>() / count);

    let sum_of = |one: usize, other: usize| -> f64 {
        points
            .iter()
            .map(|point| (point[one] - mean[one]) * (point[other] - mean[other]))
            .sum()
    };
    let (xx, yy, xy) = (sum_of(0, 0), sum_of(1, 1), sum_of(0, 1));
    let (xz, yz) = (sum_of(0, 2), sum_of(1, 2));

    let determinant = xx.mul_add(yy, -(xy * xy));

    let slope = if determinant.abs() > f64::EPSILON {
        [
            xz.mul_add(yy, -(yz * xy)) / determinant,
            yz.mul_add(xx, -(xz * xy)) / determinant,
        ]
    } else {
        [0.0; 2]
    };

    let (lowest, highest) = points
        .iter()
        .map(|[x, y, height]| height - slope[0] * x - slope[1] * y)
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), height| {
            (low.min(height), high.max(height))
        });

    (highest - lowest).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::{
        super::shape::tests::{rectangular, round, with_a_low_front_left},
        *,
    };

    #[test]
    fn a_low_corner_is_named_with_how_low_it_is() {
        let flatness = Flatness::of(&with_a_low_front_left()).unwrap();

        assert_eq!(flatness.grade, Grade::Fair);
        assert_eq!(
            flatness.headline,
            "Fair: 0.24 mm from the lowest to the highest point"
        );
        assert_eq!(flatness.findings, ["The front left corner is 0.21 mm low."]);
        assert_eq!(flatness.figures[0].value, "0.21 mm low");
        assert_eq!(flatness.figures[0].note, "At x 15, y 15");
    }

    #[test]
    fn a_flat_bed_is_good_and_nothing_stands_out() {
        let flatness = Flatness::of(&rectangular(&[&[0.01, 0.0], &[-0.02, 0.0]])).unwrap();

        assert_eq!(flatness.grade, Grade::Good);
        assert_eq!(flatness.grade.tone(), Tone::Good);
        assert_eq!(
            flatness.findings,
            ["No point is 0.05 mm away from the rest."]
        );
    }

    #[test]
    fn a_grade_follows_the_number_that_is_shown() {
        assert_eq!(Grade::of(0.204), Grade::Good);
        assert_eq!(Grade::of(0.206), Grade::Fair);
        assert_eq!(Grade::of(0.4), Grade::Fair);
        assert_eq!(Grade::of(0.41), Grade::Poor);
    }

    #[test]
    fn a_bed_that_only_slopes_is_told_what_levelling_would_leave() {
        let sloping = Flatness::of(&rectangular(&[
            &[-0.3, -0.3, -0.3],
            &[0.0, 0.02, 0.0],
            &[0.3, 0.3, 0.3],
        ]))
        .unwrap();
        let bowl = Flatness::of(&rectangular(&[
            &[0.5, 0.0, 0.5],
            &[0.0, -0.1, 0.0],
            &[0.5, 0.0, 0.5],
        ]))
        .unwrap();

        assert_eq!(sloping.grade, Grade::Poor);
        assert!(
            sloping.advice.ends_with("levelled, 0.02 mm would be left."),
            "{}",
            sloping.advice
        );
        assert!(!bowl.advice.contains("slope"), "{}", bowl.advice);
    }

    #[test]
    fn a_round_bed_counts_only_what_was_probed() {
        let flatness = Flatness::of(&round()).unwrap();
        let points = &flatness.figures[3];

        assert_eq!(points.value, "13");
        assert_eq!(flatness.grade, Grade::Good);
    }
}
