use std::f64::consts::PI;

use tiller_protocol::objects::{self, ExtruderSettings};

use super::PastPrint;
use crate::{Session, format, format::UNKNOWN};

const CUBIC_MILLIMETRES_A_CUBIC_CENTIMETRE: f64 = 1000.0;
const GRAMS_A_CUBIC_CENTIMETRE: [(&str, f64); 12] = [
    ("PLA", 1.24),
    ("PETG", 1.27),
    ("PET", 1.27),
    ("ABS", 1.04),
    ("ASA", 1.07),
    ("TPU", 1.21),
    ("PC", 1.20),
    ("PA", 1.14),
    ("NYLON", 1.14),
    ("PVA", 1.23),
    ("HIPS", 1.04),
    ("PP", 0.90),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Weight {
    BySlicer(f64),
    WorkedOut(f64),
    Unknown,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Scales {
    pub filament_diameter: Option<f64>,
}

impl Scales {
    pub fn of(session: &Session) -> Self {
        let settings = session
            .known()
            .printer
            .status()
            .setting::<ExtruderSettings>(objects::EXTRUDER);

        Self {
            filament_diameter: settings.and_then(|settings| settings.filament_diameter),
        }
    }

    pub fn weigh(self, print: &PastPrint) -> Weight {
        if print.filament <= 0.0 {
            return Weight::BySlicer(0.0);
        }

        let above_zero = |value: Option<f64>| value.filter(|value| *value > 0.0);
        let whole_length = above_zero(print.details.filament_total);
        let whole_weight = above_zero(print.details.filament_weight_total);

        if let (Some(length), Some(weight)) = (whole_length, whole_weight) {
            return Weight::BySlicer(weight * (print.filament / length));
        }

        let density = print.material().and_then(|material| density_of(&material));

        match (above_zero(self.filament_diameter), density) {
            (Some(diameter), Some(density)) => {
                let volume = PI / 4.0 * diameter * diameter * print.filament;

                Weight::WorkedOut(volume / CUBIC_MILLIMETRES_A_CUBIC_CENTIMETRE * density)
            }

            _ => Weight::Unknown,
        }
    }
}

impl Weight {
    pub fn grams(self) -> Option<f64> {
        match self {
            Self::BySlicer(grams) | Self::WorkedOut(grams) => Some(grams),
            Self::Unknown => None,
        }
    }

    pub fn words(self) -> String {
        match self {
            Self::BySlicer(grams) => format::weight(grams),
            Self::WorkedOut(grams) => format!("≈ {}", format::weight(grams)),
            Self::Unknown => UNKNOWN.to_owned(),
        }
    }
}

fn density_of(material: &str) -> Option<f64> {
    GRAMS_A_CUBIC_CENTIMETRE
        .into_iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(material))
        .map(|(_, density)| density)
}
