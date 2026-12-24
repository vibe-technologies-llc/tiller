use std::time::Duration;

use crate::{Degrees, Hold, Misfit, Scale};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TypedTarget {
    typed: Option<String>,
    misfit: Option<Misfit>,
    hold: Hold,
}

impl TypedTarget {
    pub const WHEN_OFF: &str = "off";

    pub fn text(&self, reported: f64, scale: Scale, degrees: Degrees) -> String {
        if let Some(typed) = &self.typed {
            return typed.clone();
        }

        match self.hold.shown(reported) {
            target if target > 0.0 => scale.show(degrees.of(target)),
            _ => String::new(),
        }
    }

    pub fn is_typed(&self) -> bool {
        self.typed.is_some()
    }

    pub fn problem(&self, scale: Scale, degrees: Degrees) -> Option<String> {
        self.misfit
            .map(|misfit| degrees.scale(scale).explain(misfit))
    }

    pub fn typed(&mut self, text: String) {
        self.typed = Some(text);
        self.misfit = None;
    }

    pub fn forget(&mut self) {
        self.typed = None;
        self.misfit = None;
    }

    pub fn enter(&mut self, scale: Scale, degrees: Degrees) -> Option<f64> {
        match degrees.read_a_target(self.typed.as_deref()?, scale) {
            Ok(celsius) => {
                self.forget();
                Some(celsius)
            }

            Err(misfit) => {
                self.misfit = Some(misfit);
                None
            }
        }
    }

    pub fn sent(&mut self, celsius: f64) {
        self.hold = Hold::Sent(celsius);
    }

    pub fn refused(&mut self) {
        self.hold.refused();
    }

    pub fn taken(&mut self, now: Duration) {
        self.hold.taken(now);
    }

    pub fn settle(&mut self, now: Duration) -> Option<Duration> {
        self.hold.settle(now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BED: Scale = Scale {
        lowest: 0.0,
        highest: 110.0,
        step: 5.0,
        decimals: 0,
    };

    const CELSIUS: Degrees = Degrees::Celsius;

    #[test]
    fn what_is_typed_is_sent_only_when_entered_and_outlives_every_report() {
        let mut target = TypedTarget::default();

        assert_eq!(target.text(60.0, BED, CELSIUS), "60");
        assert_eq!(target.text(0.0, BED, CELSIUS), "");
        assert_eq!(target.enter(BED, CELSIUS), None);

        target.typed("7".to_owned());
        target.typed("70".to_owned());

        assert_eq!(target.text(61.0, BED, CELSIUS), "70");
        assert_eq!(target.enter(BED, CELSIUS), Some(70.0));
        assert_eq!(target.enter(BED, CELSIUS), None);

        target.sent(70.0);

        assert_eq!(target.text(61.0, BED, CELSIUS), "70");
        assert!(!target.is_typed());
    }

    #[test]
    fn a_number_out_of_reach_stays_to_be_mended_and_says_why() {
        let mut target = TypedTarget::default();

        target.typed("600".to_owned());

        assert_eq!(target.enter(BED, CELSIUS), None);
        assert_eq!(target.text(0.0, BED, CELSIUS), "600");
        assert_eq!(target.problem(BED, CELSIUS).unwrap(), "At most 110");

        target.typed("60".to_owned());

        assert_eq!(target.problem(BED, CELSIUS), None);

        target.forget();

        assert_eq!(target.text(45.0, BED, CELSIUS), "45");
    }

    #[test]
    fn a_refusal_shows_what_the_printer_holds_and_a_new_entry_survives_it() {
        let mut target = TypedTarget::default();

        target.sent(70.0);
        target.typed("80".to_owned());
        target.refused();

        assert_eq!(target.text(45.0, BED, CELSIUS), "80");

        target.forget();

        assert_eq!(target.text(45.0, BED, CELSIUS), "45");
    }

    #[test]
    fn what_is_typed_in_fahrenheit_is_sent_in_celsius_and_nought_is_off_there_too() {
        let mut target = TypedTarget::default();
        let fahrenheit = Degrees::Fahrenheit;

        assert_eq!(target.text(60.0, BED, fahrenheit), "140");
        assert_eq!(target.text(0.0, BED, fahrenheit), "");

        for (typed, entered) in [("230", 110.0), ("212", 100.0), ("0", 0.0)] {
            target.typed(typed.to_owned());

            assert_eq!(target.enter(BED, fahrenheit), Some(entered), "{typed}");
        }

        target.typed("231".to_owned());

        assert_eq!(target.enter(BED, fahrenheit), None);
        assert_eq!(target.problem(BED, fahrenheit).unwrap(), "At most 230");
    }
}
