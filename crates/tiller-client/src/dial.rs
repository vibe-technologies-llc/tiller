use crate::{Fan, Heater, Pin, Printer, Scale, Sensor};

const PERCENT: f64 = 100.0;
const PERCENT_SIGN: &str = "%";
const DEGREES: &str = "°C";
const NO_UNIT: &str = "";
const USUAL_HIGHEST_FACTOR: f64 = 200.0;
const FACTOR_DECIMALS: usize = 1;
const WHOLE_NUMBERS_FROM: f64 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dial {
    pub value: f64,
    pub scale: Scale,
    pub unit: &'static str,
}

impl Dial {
    fn of_a_share(share: f64, lowest: f64, highest: f64, decimals: usize) -> Self {
        let value = share * PERCENT;

        Self {
            value,
            scale: Scale {
                lowest: lowest.min(value),
                highest: highest.max(value),
                step: 1.0,
                decimals,
            },
            unit: PERCENT_SIGN,
        }
    }

    fn of_a_target(target: f64, highest: f64) -> Self {
        Self {
            value: target,
            scale: Scale {
                lowest: 0.0,
                highest,
                step: 1.0,
                decimals: 0,
            },
            unit: DEGREES,
        }
    }
}

impl Heater {
    pub fn dial(&self) -> Option<Dial> {
        self.highest
            .map(|highest| Dial::of_a_target(self.target, highest))
    }
}

impl Sensor {
    pub fn dial(&self) -> Option<Dial> {
        let highest = self.highest.filter(|_| self.has_target())?;

        Some(Dial::of_a_target(self.target.unwrap_or_default(), highest))
    }
}

impl Fan {
    pub fn dial(&self) -> Dial {
        Dial::of_a_share(self.speed, 0.0, PERCENT, 0)
    }
}

impl Pin {
    pub fn dial(&self) -> Option<Dial> {
        self.is_pwm.then_some(Dial {
            value: self.value,
            scale: Scale {
                lowest: 0.0,
                highest: self.scale,
                step: self.scale / PERCENT,
                decimals: if self.scale < WHOLE_NUMBERS_FROM {
                    2
                } else {
                    0
                },
            },
            unit: NO_UNIT,
        })
    }
}

impl Printer {
    pub fn speed_dial(&self) -> Dial {
        Dial::of_a_share(
            self.speed_factor(),
            1.0,
            USUAL_HIGHEST_FACTOR,
            FACTOR_DECIMALS,
        )
    }

    pub fn flow_dial(&self) -> Dial {
        Dial::of_a_share(self.flow(), 1.0, USUAL_HIGHEST_FACTOR, FACTOR_DECIMALS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pin(scale: f64, is_pwm: bool) -> Pin {
        Pin {
            object: "output_pin light".to_owned(),
            name: "Light".to_owned(),
            value: scale / 2.0,
            scale,
            is_pwm,
            is_settable: true,
        }
    }

    #[test]
    fn a_share_beyond_the_usual_stretches_its_dial() {
        let usual = Dial::of_a_share(1.0, 1.0, USUAL_HIGHEST_FACTOR, FACTOR_DECIMALS);
        let fast = Dial::of_a_share(3.0, 1.0, USUAL_HIGHEST_FACTOR, FACTOR_DECIMALS);

        assert_eq!(usual.scale.show(usual.value), "100");
        assert_eq!(usual.scale.show(usual.scale.highest), "200");
        assert_eq!(fast.scale.show(fast.scale.highest), "300");
    }

    #[test]
    fn a_pin_is_dialled_on_its_own_scale_and_a_digital_one_not_at_all() {
        let fine = pin(1.0, true).dial().unwrap();
        let coarse = pin(255.0, true).dial().unwrap();

        assert_eq!(fine.scale.show(fine.value), "0.50");
        assert_eq!(coarse.scale.show(coarse.scale.highest), "255");
        assert_eq!(pin(1.0, false).dial(), None);
    }
}
