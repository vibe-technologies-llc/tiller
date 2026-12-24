use std::collections::BTreeMap;

use super::{LineKind, piece::Look};

const A_SPEED_OF_ITS_OWN: u32 = 60;
const FASTEST_COUNTED: u32 = 60_000;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    kinds: [f64; LineKind::ALL.len()],
    tools: BTreeMap<u8, f64>,
    speeds: BTreeMap<u32, f64>,
}

impl Tally {
    pub fn kinds(&self) -> impl Iterator<Item = (LineKind, f64)> {
        LineKind::ALL
            .into_iter()
            .zip(self.kinds)
            .filter(|(_, length)| *length > 0.0)
    }

    pub fn tools(&self) -> impl Iterator<Item = (u8, f64)> {
        self.tools.iter().map(|(tool, length)| (*tool, *length))
    }

    pub fn speeds(&self) -> impl Iterator<Item = (f64, f64)> {
        self.speeds
            .iter()
            .map(|(speed, length)| (f64::from(*speed), *length))
    }

    pub(super) fn count(&mut self, look: Look, length: f64) {
        let speed = look.millimetres_a_minute.min(FASTEST_COUNTED) / A_SPEED_OF_ITS_OWN;

        self.kinds[look.kind as usize] += length;
        *self.tools.entry(look.tool).or_default() += length;
        *self.speeds.entry(speed).or_default() += length;
    }
}
