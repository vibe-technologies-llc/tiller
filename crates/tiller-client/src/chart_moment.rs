use std::time::Duration;

use crate::{Session, chart::Curve, format};

#[derive(Clone, Debug, PartialEq)]
pub struct ChartMoment {
    pub share: f64,
    pub when: String,
    pub values: Vec<ValueThen>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValueThen {
    pub name: String,
    pub colour: usize,
    pub temperature: String,
}

impl ChartMoment {
    pub const STEP: f64 = 0.025;

    pub fn stepped(from: Option<f64>, steps: f64) -> f64 {
        from.map_or(1.0, |share| (share + Self::STEP * steps).clamp(0.0, 1.0))
    }

    pub fn of(session: &Session, span: Duration, share: f64) -> Option<Self> {
        let is_old = session.known().old_since.is_some();

        Self::among(&Curve::all(session, span), span, share, is_old)
    }

    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss
    )]
    fn among(curves: &[Curve], span: Duration, share: f64, is_old: bool) -> Option<Self> {
        if !share.is_finite() || curves.is_empty() || span.is_zero() {
            return None;
        }

        let age = ((1.0 - share.clamp(0.0, 1.0)) * span.as_secs_f64()).round() as usize;
        let ago = format::duration(Duration::from_secs(age as u64));

        Some(Self {
            share: 1.0 - age as f64 / span.as_secs_f64(),
            when: match (age, is_old) {
                (0, false) => "Now".to_owned(),
                (0, true) => "Last reading".to_owned(),
                (_, false) => format!("{ago} ago"),
                (_, true) => format!("{ago} before the last"),
            },
            values: curves
                .iter()
                .map(|curve| ValueThen {
                    name: curve.name.clone(),
                    colour: curve.colour,
                    temperature: curve.shown(
                        curve
                            .newest_first
                            .get(age)
                            .and_then(|reading| reading.temperature),
                    ),
                })
                .collect(),
        })
    }

    pub fn in_words(&self) -> String {
        let values: Vec<_> = self
            .values
            .iter()
            .map(|value| format!("{} {}", value.name, value.temperature))
            .collect();

        format!("{}: {}", self.when, values.join(", "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Degrees, Reading};

    fn curve(temperatures: &[Option<f64>]) -> Curve {
        Curve {
            name: "Bed".to_owned(),
            colour: 1,
            degrees: Degrees::default(),
            newest_first: temperatures
                .iter()
                .rev()
                .map(|temperature| Reading {
                    temperature: *temperature,
                    ..Reading::default()
                })
                .collect(),
        }
    }

    #[test]
    fn any_moment_of_the_curve_is_told_in_words() {
        let curves = [curve(&[Some(20.0), None, Some(60.0)])];
        let span = Duration::from_secs(100);

        let words = |share| {
            ChartMoment::among(&curves, span, share, false)
                .unwrap()
                .in_words()
        };

        assert_eq!(words(1.0), "Now: Bed 60.0 °C");
        assert_eq!(words(9.0), "Now: Bed 60.0 °C");
        assert_eq!(words(0.99), "1 s ago: Bed –");
        assert_eq!(words(0.976), "2 s ago: Bed 20.0 °C");
        assert_eq!(words(0.0), "1 min 40 s ago: Bed –");
        assert_eq!(ChartMoment::among(&curves, span, f64::NAN, false), None);
        assert_eq!(ChartMoment::among(&[], span, 1.0, false), None);
    }

    #[test]
    fn keys_begin_at_now_and_stop_at_both_ends() {
        let steps = [
            (None, -1.0, 1.0),
            (Some(1.0), 1.0, 1.0),
            (Some(0.5), -1.0, 0.475),
            (Some(0.01), -1.0, 0.0),
        ];

        for (from, by, to) in steps {
            assert!((ChartMoment::stepped(from, by) - to).abs() < 1e-9);
        }
    }
}
