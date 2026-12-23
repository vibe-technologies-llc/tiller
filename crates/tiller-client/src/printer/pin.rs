use tiller_protocol::{
    StatusTree,
    objects::{self, OutputPinSettings},
};

use super::names;
use crate::Action;

const OUTPUT_PIN: &str = "output_pin";
const PIN_KINDS: [&str; 3] = [OUTPUT_PIN, "pwm_tool", "pwm_cycle_time"];
const USUAL_SCALE: f64 = 1.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Pin {
    pub object: String,
    pub name: String,
    pub value: f64,
    pub scale: f64,
    pub is_pwm: bool,
    pub is_settable: bool,
}

impl Pin {
    pub fn is_on(&self) -> bool {
        self.value > 0.0
    }

    pub fn switch(&self) -> Action {
        Action::SetPin {
            object: self.object.clone(),
            value: if self.is_on() { 0.0 } else { self.scale },
        }
    }

    pub(super) fn is_one(object: &str) -> bool {
        PIN_KINDS.contains(&names::kind(object))
    }

    pub(super) fn read(status: &StatusTree, object: &str) -> Option<Self> {
        let pin: objects::OutputPin = status.read(object)?;
        let settings: OutputPinSettings = status.setting(object).unwrap_or_default();

        let is_pwm = settings.pwm || names::kind(object) != OUTPUT_PIN;
        let scale = settings.scale.filter(|_| is_pwm).unwrap_or(USUAL_SCALE);

        Some(Self {
            object: object.to_owned(),
            name: names::display_name(object),
            value: pin.fraction * scale,
            scale,
            is_pwm,
            is_settable: settings.static_value.is_none(),
        })
    }
}
