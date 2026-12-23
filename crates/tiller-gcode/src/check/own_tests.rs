use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::checks::Check;

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OwnTest {
    NozzleAtMost(f64),
    BedAtMost(f64),
    SpeedAtMost(f64),
    HeightAtLeast(f64),
    Never(String),
    Always(String),
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Tests {
    pub own: Vec<OwnTest>,
    pub switched_off: BTreeSet<Check>,
}

impl OwnTest {
    pub fn title(&self) -> String {
        match self {
            Self::NozzleAtMost(highest) => format!("Nozzle at most {highest} °C"),
            Self::BedAtMost(highest) => format!("Bed at most {highest} °C"),
            Self::SpeedAtMost(fastest) => format!("At most {fastest} mm a second"),
            Self::HeightAtLeast(lowest) => format!("Nozzle never lower than {lowest} mm"),
            Self::Never(instruction) => format!("Never {}", named(instruction)),
            Self::Always(instruction) => format!("Always {}", named(instruction)),
        }
    }
}

impl Tests {
    pub fn is_on(&self, check: Check) -> bool {
        !self.switched_off.contains(&check)
    }
}

pub fn is_named(instruction: &str, name: &str) -> bool {
    instruction.trim().eq_ignore_ascii_case(name)
}

fn named(instruction: &str) -> String {
    instruction.trim().to_uppercase()
}
