use tiller_gcode::{LineKind, Toolpaths};

use super::{Colouring, Hue, inks::SpeedRanges};
use crate::format;

const LESS_THAN_CAN_BE_TOLD: f64 = 0.01;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum LegendKey {
    Kind(LineKind),
    Speed(usize),
    Tool(u8),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LegendEntry {
    pub key: LegendKey,
    pub name: String,
    pub share: String,
    pub hue: Hue,
    pub is_shown: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Legend {
    pub entries: Vec<LegendEntry>,
}

impl Legend {
    pub const SHOW_ALONE: &str = "Press one to see it alone";

    pub(super) fn of(
        paths: &Toolpaths,
        colouring: Colouring,
        speeds: SpeedRanges,
        alone: Option<LegendKey>,
    ) -> Self {
        let tally = paths.tally();
        let lengths: Vec<(LegendKey, String, f64)> = match colouring {
            Colouring::Feature => tally
                .kinds()
                .map(|(kind, length)| (LegendKey::Kind(kind), kind.title().to_owned(), length))
                .collect(),

            Colouring::Speed => in_ranges(tally.speeds(), speeds),

            Colouring::Tool => tally
                .tools()
                .map(|(tool, length)| (LegendKey::Tool(tool), format!("T{tool}"), length))
                .collect(),
        };
        let whole: f64 = lengths.iter().map(|(_, _, length)| length).sum();

        Self {
            entries: lengths
                .into_iter()
                .map(|(key, name, length)| LegendEntry {
                    key,
                    name,
                    share: share(length / whole),
                    hue: key.hue(),
                    is_shown: alone.is_none_or(|alone| alone == key),
                })
                .collect(),
        }
    }
}

fn in_ranges(
    lengths: impl Iterator<Item = (f64, f64)>,
    speeds: SpeedRanges,
) -> Vec<(LegendKey, String, f64)> {
    let mut ranges = std::collections::BTreeMap::<usize, f64>::new();

    for (speed, length) in lengths {
        *ranges.entry(speeds.range_of(speed)).or_default() += length;
    }

    ranges
        .into_iter()
        .map(|(range, length)| (LegendKey::Speed(range), speeds.name(range), length))
        .collect()
}

fn share(share: f64) -> String {
    if share < LESS_THAN_CAN_BE_TOLD {
        "under 1 %".to_owned()
    } else {
        format::percentage(share)
    }
}
