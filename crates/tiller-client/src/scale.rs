use std::fmt;

use crate::format;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale {
    pub lowest: f64,
    pub highest: f64,
    pub step: f64,
    pub decimals: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Misfit {
    NotANumber,
    TooLow,
    TooHigh,
}

impl Scale {
    pub fn show(self, value: f64) -> String {
        let goes_in_wholes = self.step >= 1.0;
        let is_whole = self.rounded(value).fract() == 0.0;

        format::fixed(
            value,
            if goes_in_wholes && is_whole {
                0
            } else {
                self.decimals
            },
        )
    }

    pub fn read(self, text: &str) -> Result<f64, Misfit> {
        let value: f64 = text
            .trim()
            .replace(',', ".")
            .parse()
            .map_err(|_| Misfit::NotANumber)?;

        if !value.is_finite() {
            Err(Misfit::NotANumber)
        } else if value < self.lowest {
            Err(Misfit::TooLow)
        } else if value > self.highest {
            Err(Misfit::TooHigh)
        } else {
            Ok(value)
        }
    }

    pub fn stepped(self, value: f64, steps: f64) -> f64 {
        self.rounded(value + self.step * steps)
            .clamp(self.lowest, self.highest)
    }

    pub fn rounded(self, value: f64) -> f64 {
        format!("{value:.*}", self.decimals)
            .parse()
            .unwrap_or(value)
    }

    pub fn explain(self, misfit: Misfit) -> String {
        match misfit {
            Misfit::NotANumber => misfit.to_string(),
            Misfit::TooLow => format!("{misfit} {}", self.show(self.lowest)),
            Misfit::TooHigh => format!("{misfit} {}", self.show(self.highest)),
        }
    }
}

#[must_use]
pub fn figure_to_type(label: &str, shown: &str) -> String {
    format!("{shown}, type {label}")
}

impl fmt::Display for Misfit {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::NotANumber => "Not a number",
            Self::TooLow => "At least",
            Self::TooHigh => "At most",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOZZLE: Scale = Scale {
        lowest: 0.0,
        highest: 300.0,
        step: 5.0,
        decimals: 0,
    };
    const OFFSET: Scale = Scale {
        lowest: -2.0,
        highest: 2.0,
        step: 0.05,
        decimals: 3,
    };

    #[test]
    fn a_number_is_read_with_either_decimal_mark_and_held_to_its_limits() {
        assert_eq!(OFFSET.read(" 0,125 "), Ok(0.125));
        assert_eq!(OFFSET.read("-0.05"), Ok(-0.05));
        assert_eq!(NOZZLE.read("301"), Err(Misfit::TooHigh));
        assert_eq!(NOZZLE.read("-1"), Err(Misfit::TooLow));

        for text in ["", "warm", "NaN", "inf", "1.2.3"] {
            assert_eq!(NOZZLE.read(text), Err(Misfit::NotANumber), "{text:?}");
        }

        assert_eq!(NOZZLE.explain(Misfit::TooHigh), "At most 300");
        assert_eq!(OFFSET.explain(Misfit::TooLow), "At least -2.000");
    }

    #[test]
    fn a_fraction_on_a_scale_of_wholes_is_shown_only_where_there_is_one() {
        let speed = Scale {
            lowest: 1.0,
            highest: 200.0,
            step: 1.0,
            decimals: 1,
        };

        assert_eq!(speed.show(100.0), "100");
        assert_eq!(speed.show(103.499_999_999), "103.5");
        assert_eq!(speed.show(99.999_999), "100");
        assert_eq!(OFFSET.show(1.0), "1.000");
    }

    #[test]
    fn a_figure_that_is_typed_over_is_named_by_what_it_shows_and_what_it_sets() {
        assert_eq!(figure_to_type("Part fan", "40 %"), "40 %, type Part fan");
    }

    #[test]
    fn steps_stop_at_the_limits_and_gather_no_rounding_errors() {
        let climbed = (0..3).fold(0.0, |value, _| OFFSET.stepped(value, 1.0));

        assert_eq!(OFFSET.show(climbed), "0.150");
        assert!((climbed - 0.15).abs() < f64::EPSILON);
        assert!((NOZZLE.stepped(298.0, 1.0) - 300.0).abs() < f64::EPSILON);
        assert!(NOZZLE.stepped(12.0, -10.0).abs() < f64::EPSILON);
    }
}
