use tiller_client::{Dial, Scale};

use crate::{MobileError, PrinterAction, PrinterControl, ShownButton, ShownDial};

const OFF: &str = "0";

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownScale {
    pub lowest: f64,
    pub highest: f64,
    pub step: f64,
    pub decimals: u8,
    pub unit: String,
}

#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum TypedNumber {
    Fits { value: f64 },
    Misfit { words: String },
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownTypedSetting {
    pub button: ShownButton,
    pub problem: Option<String>,
}

impl ShownScale {
    pub(crate) fn of(dial: &Dial) -> Self {
        Self::from_parts(dial.scale, dial.unit)
    }

    pub(crate) fn from_parts(scale: Scale, unit: &str) -> Self {
        let Scale {
            lowest,
            highest,
            step,
            decimals,
        } = scale;

        Self {
            lowest,
            highest,
            step,
            decimals: u8::try_from(decimals).unwrap_or(u8::MAX),
            unit: unit.to_owned(),
        }
    }

    pub(crate) fn show(&self, value: f64, scale: Scale) -> String {
        let written = scale.show(value);

        if self.unit.is_empty() {
            written
        } else {
            format!("{written} {}", self.unit)
        }
    }

    fn checked(&self) -> Result<Scale, MobileError> {
        let Self {
            lowest,
            highest,
            step,
            ..
        } = *self;

        finite(step)?;

        if lowest.is_finite() && highest.is_finite() && lowest <= highest {
            Ok(Scale {
                lowest,
                highest,
                step,
                decimals: self.decimals.into(),
            })
        } else {
            Err(MobileError::NotAScale { lowest, highest })
        }
    }
}

#[uniffi::export]
pub fn show_number(scale: ShownScale, value: f64) -> Result<String, MobileError> {
    Ok(scale.show(finite(value)?, scale.checked()?))
}

#[uniffi::export]
pub fn written_number(scale: ShownScale, value: f64) -> Result<String, MobileError> {
    Ok(scale.checked()?.show(finite(value)?))
}

#[uniffi::export]
pub fn read_number(scale: ShownScale, text: String) -> Result<TypedNumber, MobileError> {
    let scale = scale.checked()?;

    Ok(match scale.read(&text) {
        Ok(value) => TypedNumber::Fits { value },

        Err(misfit) => TypedNumber::Misfit {
            words: scale.explain(misfit),
        },
    })
}

#[uniffi::export]
pub fn read_setting(dial: ShownDial, text: String) -> Result<TypedNumber, MobileError> {
    if matches!(dial.control, PrinterControl::Target { .. }) && text.trim() == OFF {
        return Ok(TypedNumber::Fits { value: 0.0 });
    }

    read_number(dial.scale, text)
}

#[uniffi::export]
pub fn typed_setting(dial: ShownDial, text: String) -> Result<ShownTypedSetting, MobileError> {
    let (value, problem) = match read_setting(dial.clone(), text)? {
        TypedNumber::Fits { value } => (dial.scale.checked()?.rounded(value), None),
        TypedNumber::Misfit { words } => (dial.value, Some(words)),
    };
    let mut button = ShownButton {
        label: dial.control.turned_to(value).label(),
        refused: dial.refused,
        is_waiting: false,
        action: PrinterAction::Tune {
            control: dial.control,
            value,
        },
    };

    if let Some(words) = &problem {
        button.hold_back(words);
    }

    Ok(ShownTypedSetting { button, problem })
}

#[uniffi::export]
pub fn step_number(scale: ShownScale, value: f64, steps: f64) -> Result<f64, MobileError> {
    Ok(scale.checked()?.stepped(finite(value)?, finite(steps)?))
}

fn finite(value: f64) -> Result<f64, MobileError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(MobileError::NotANumber)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn percent() -> ShownScale {
        ShownScale {
            lowest: 0.0,
            highest: 100.0,
            step: 5.0,
            decimals: 0,
            unit: "%".to_owned(),
        }
    }

    #[test]
    fn a_number_is_written_read_and_stepped_on_its_scale() {
        let read = |text: &str| read_number(percent(), text.to_owned()).unwrap();

        assert_eq!(show_number(percent(), 70.2).unwrap(), "70 %");
        assert_eq!(written_number(percent(), 70.2).unwrap(), "70");
        assert_eq!(read("70,5"), TypedNumber::Fits { value: 70.5 });
        assert_eq!(
            read("101"),
            TypedNumber::Misfit {
                words: "At most 100".to_owned()
            }
        );
        assert!((step_number(percent(), 98.0, 1.0).unwrap() - 100.0).abs() < f64::EPSILON);
    }

    #[test]
    fn a_scale_that_makes_no_sense_is_an_error_and_no_panic() {
        let upside_down = ShownScale {
            lowest: 2.0,
            highest: 1.0,
            ..percent()
        };
        let endless = ShownScale {
            highest: f64::NAN,
            ..percent()
        };

        for scale in [upside_down, endless] {
            assert!(matches!(
                step_number(scale, 1.0, 1.0),
                Err(MobileError::NotAScale { .. })
            ));
        }

        assert!(matches!(
            show_number(percent(), f64::NAN),
            Err(MobileError::NotANumber)
        ));
    }
}
