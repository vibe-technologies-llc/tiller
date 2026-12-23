use std::time::Duration;

use crate::{Hold, Misfit, Scale};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TypedTarget {
    typed: Option<String>,
    misfit: Option<Misfit>,
    hold: Hold,
}

impl TypedTarget {
    pub const WHEN_OFF: &str = "off";

    pub fn text(&self, reported: f64, scale: Scale) -> String {
        if let Some(typed) = &self.typed {
            return typed.clone();
        }

        match self.hold.shown(reported) {
            target if target > 0.0 => scale.show(target),
            _ => String::new(),
        }
    }

    pub fn is_typed(&self) -> bool {
        self.typed.is_some()
    }

    pub fn problem(&self, scale: Scale) -> Option<String> {
        self.misfit.map(|misfit| scale.explain(misfit))
    }

    pub fn typed(&mut self, text: String) {
        self.typed = Some(text);
        self.misfit = None;
    }

    pub fn forget(&mut self) {
        self.typed = None;
        self.misfit = None;
    }

    pub fn enter(&mut self, scale: Scale) -> Option<f64> {
        match scale.read(self.typed.as_deref()?) {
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

    #[test]
    fn what_is_typed_is_sent_only_when_entered_and_outlives_every_report() {
        let mut target = TypedTarget::default();

        assert_eq!(target.text(60.0, BED), "60");
        assert_eq!(target.text(0.0, BED), "");
        assert_eq!(target.enter(BED), None);

        target.typed("7".to_owned());
        target.typed("70".to_owned());

        assert_eq!(target.text(61.0, BED), "70");
        assert_eq!(target.enter(BED), Some(70.0));
        assert_eq!(target.enter(BED), None);

        target.sent(70.0);

        assert_eq!(target.text(61.0, BED), "70");
        assert!(!target.is_typed());
    }

    #[test]
    fn a_number_out_of_reach_stays_to_be_mended_and_says_why() {
        let mut target = TypedTarget::default();

        target.typed("600".to_owned());

        assert_eq!(target.enter(BED), None);
        assert_eq!(target.text(0.0, BED), "600");
        assert_eq!(target.problem(BED).unwrap(), "At most 110");

        target.typed("60".to_owned());

        assert_eq!(target.problem(BED), None);

        target.forget();

        assert_eq!(target.text(45.0, BED), "45");
    }

    #[test]
    fn a_refusal_shows_what_the_printer_holds_and_a_new_entry_survives_it() {
        let mut target = TypedTarget::default();

        target.sent(70.0);
        target.typed("80".to_owned());
        target.refused();

        assert_eq!(target.text(45.0, BED), "80");

        target.forget();

        assert_eq!(target.text(45.0, BED), "45");
    }
}
