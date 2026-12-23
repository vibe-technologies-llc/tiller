use std::collections::BTreeMap;

use crate::check::finding::Place;

pub const NOZZLE: &str = "extruder";
pub const BED: &str = "heater_bed";

pub const HOT_ENOUGH_TO_CLOG: f64 = 100.0;
pub const HOT_ENOUGH_TO_OOZE: f64 = 150.0;

const MOST_HEATERS: usize = 64;
const PUSHED_WHILE_STILL_HOT: f64 = 20.0;

#[derive(Clone, Debug, PartialEq)]
pub enum Asked {
    Never,
    Unknown,
    Degrees { target: f64, place: Place },
}

#[derive(Clone, Debug, PartialEq)]
struct Heater {
    asked: Asked,
    at_least: Option<f64>,
    is_settled: bool,
    may_be_hot: bool,
    pushed_since: f64,
}

impl Heater {
    fn new(asked: Asked) -> Self {
        Self {
            asked,
            at_least: None,
            is_settled: false,
            may_be_hot: false,
            pushed_since: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cold {
    NeverHeated,
    TooLittle { asked: f64, is_certain: bool },
    NotWaitedFor { asked: f64 },
    CoolingDown,
}

#[derive(Debug)]
pub struct Heat {
    heaters: BTreeMap<String, Heater>,
    others_are_known: bool,
    active: Option<String>,
}

impl Heat {
    pub fn new(is_known: bool) -> Self {
        Self {
            heaters: BTreeMap::new(),
            others_are_known: is_known,
            active: Some(NOZZLE.to_owned()),
        }
    }

    pub fn forget(&mut self) {
        self.heaters.clear();
        self.others_are_known = false;
    }

    pub fn activate(&mut self, extruder: Option<String>) {
        self.active = extruder;
    }

    pub fn active(&self) -> Option<&str> {
        self.active.as_deref()
    }

    fn heater(&mut self, name: &str) -> &mut Heater {
        let asked = if self.others_are_known {
            Asked::Never
        } else {
            Asked::Unknown
        };

        if self.heaters.len() >= MOST_HEATERS && !self.heaters.contains_key(name) {
            self.heaters.clear();
            self.others_are_known = false;
        }

        self.heaters
            .entry(name.to_owned())
            .or_insert_with(|| Heater::new(asked))
    }

    pub fn set(&mut self, name: &str, target: Option<f64>, waits: bool, place: Place) {
        let heater = self.heater(name);

        let Some(target) = target else {
            *heater = Heater::new(Asked::Unknown);
            return;
        };

        heater.may_be_hot |= heater.at_least.is_some() || heater.asked == Asked::Unknown;
        heater.pushed_since = 0.0;
        heater.is_settled = waits && target > 0.0;

        heater.at_least = if heater.is_settled {
            Some(target)
        } else {
            heater
                .at_least
                .filter(|_| target > 0.0)
                .map(|at_least| at_least.min(target))
        };
        heater.asked = Asked::Degrees { target, place };
    }

    pub fn is_seen_at(&mut self, name: &str, lowest: Option<f64>) {
        let heater = self.heater(name);

        heater.at_least = lowest;
        heater.is_settled = false;
        heater.may_be_hot = heater.may_be_hot || lowest.is_some();
    }

    pub fn turn_all_off(&mut self, place: &Place) {
        let known: Vec<String> = self.heaters.keys().cloned().collect();

        for name in known {
            self.set(&name, Some(0.0), false, place.clone());
        }
    }

    pub fn is_the_nozzle_hot(&self, hot: f64) -> bool {
        self.active
            .as_ref()
            .and_then(|active| self.heaters.get(active))
            .is_some_and(|heater| {
                heater.at_least.is_some_and(|at_least| at_least >= hot)
                    && matches!(&heater.asked, Asked::Degrees { target, .. } if *target >= hot)
            })
    }

    pub fn push(&mut self, pushed: f64, needed: f64) -> Option<Cold> {
        let active = self.active.clone()?;
        let heater = self.heater(&active);

        let target = match heater.asked {
            Asked::Unknown => return None,
            Asked::Never => return Some(Cold::NeverHeated),
            Asked::Degrees { target, .. } => target,
        };

        let is_enough = |degrees: f64| degrees >= needed;

        if heater.at_least.is_some_and(is_enough) {
            return None;
        }

        if is_enough(target) {
            return (!heater.may_be_hot).then_some(Cold::NotWaitedFor { asked: target });
        }

        if heater.is_settled || !heater.may_be_hot {
            return Some(Cold::TooLittle {
                asked: target,
                is_certain: heater.is_settled,
            });
        }

        heater.pushed_since += pushed.max(0.0);

        (heater.pushed_since > PUSHED_WHILE_STILL_HOT).then_some(Cold::CoolingDown)
    }

    pub fn left_on(&self) -> impl Iterator<Item = (&str, f64, &Place)> {
        self.heaters
            .iter()
            .filter_map(|(name, heater)| match &heater.asked {
                Asked::Degrees { target, place } if *target > 0.0 => {
                    Some((name.as_str(), *target, place))
                }

                _ => None,
            })
    }
}
