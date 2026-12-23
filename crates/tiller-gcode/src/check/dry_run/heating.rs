use std::borrow::Cow;

use super::{
    DryRun,
    heat::{self, BED, Cold, NOZZLE},
};
use crate::check::{
    finding::Certainty,
    given::{Amount, Given},
    limits::{HeaterLimits, is_extruder},
    notes::Notes,
    own_tests::OwnTest,
    problem::{HeatBound, Problem},
    reading,
};

const MILLISECONDS: f64 = 1000.0;
const LONG_TO_STAND_STILL: f64 = 300.0;

const NO_NOZZLE_IS_HOTTER: f64 = 500.0;
const NO_BED_IS_HOTTER: f64 = 200.0;
const NOTHING_ELSE_IS_HOTTER: f64 = 300.0;

const GENERIC_HEATER: &str = "heater_generic ";
const COLDEST_WHERE_NOTHING_IS_KNOWN: f64 = 100.0;

impl DryRun<'_> {
    pub fn heat(&mut self, instruction: &str, given: &Given<'_>, notes: &mut Notes) {
        let (heater, value) = match instruction {
            "M140" | "M190" => (Some(BED.to_owned()), "S"),
            "SET_HEATER_TEMPERATURE" => (given.text("HEATER").map(short_name), "TARGET"),
            _ => (self.extruder_of(given), "S"),
        };

        let Some(heater) = heater else {
            self.heat.forget();
            return;
        };

        let target = given.number(value).or(0.0).known();
        let place = notes.here(given.range());

        if let Some(target) = target {
            self.check_a_target(&heater, target, given, value, notes);
        }

        self.heat.set(
            &heater,
            target,
            matches!(instruction, "M109" | "M190"),
            place,
        );
    }

    fn extruder_of(&self, given: &Given<'_>) -> Option<String> {
        match given.number("T") {
            Amount::Absent => self.heat.active().map(str::to_owned),
            Amount::Unknown => None,
            Amount::Is(number) if number <= 0.0 => Some(NOZZLE.to_owned()),
            Amount::Is(number) => Some(format!("{NOZZLE}{number}")),
        }
    }

    fn check_a_target(
        &self,
        heater: &str,
        asked: f64,
        given: &Given<'_>,
        value: &str,
        notes: &mut Notes,
    ) {
        let is_spelled = value == "TARGET";
        let named = if is_spelled { "HEATER" } else { "T" };

        let limits = match self.limits() {
            None => None,

            Some(limits) => {
                let known = limits.heater(heater);

                if known.is_none() && (is_spelled || asked > 0.0) {
                    notes.add(
                        Problem::NoSuchHeater {
                            heater: heater.to_owned(),
                            nearest: reading::nearest_heater(heater, limits),
                        },
                        self.at_most,
                        given.range_of(named),
                    );

                    return;
                }

                known
            }
        };

        if let Some((problem, certainty)) = self.trouble_with_a_target(heater, asked, limits) {
            notes.add(problem, certainty, given.range_of(value));
        }

        self.compare_heat_with_the_owners(heater, asked, given, value, notes);
    }

    fn trouble_with_a_target(
        &self,
        heater: &str,
        asked: f64,
        limits: Option<&HeaterLimits>,
    ) -> Option<(Problem, Certainty)> {
        let heater = heater.to_owned();

        if let Some(lowest) = limits.and_then(|limits| limits.lowest)
            && asked < lowest
            && asked != 0.0
        {
            let problem = Problem::TooCold {
                heater,
                asked,
                lowest,
            };

            return Some((problem, self.at_most));
        }

        let (highest, certainty) = match limits.and_then(|limits| limits.highest) {
            Some(highest) => (HeatBound::Printer(highest), self.at_most),
            None => (
                HeatBound::Reason(beyond_reason(&heater)),
                Certainty::Possible,
            ),
        };

        let (HeatBound::Printer(degrees) | HeatBound::Reason(degrees)) = highest;

        (asked > degrees).then_some((
            Problem::TooHot {
                heater,
                asked,
                highest,
            },
            certainty,
        ))
    }

    fn compare_heat_with_the_owners(
        &self,
        heater: &str,
        asked: f64,
        given: &Given<'_>,
        value: &str,
        notes: &mut Notes,
    ) {
        let broken = notes
            .tests
            .own
            .iter()
            .find(|test| match test {
                OwnTest::NozzleAtMost(highest) => is_extruder(heater) && asked > *highest,
                OwnTest::BedAtMost(highest) => heater == BED && asked > *highest,
                _ => false,
            })
            .cloned();

        if let Some(test) = broken {
            notes.add(
                Problem::OwnTestFailed {
                    test,
                    found: Some(asked),
                },
                self.at_most,
                given.range_of(value),
            );
        }
    }

    pub fn wait_for_heat(&mut self, given: &Given<'_>) {
        match given.text("SENSOR").map(short_name) {
            Some(sensor) => {
                let lowest = given.number("MINIMUM").known();

                self.heat.is_seen_at(&sensor, lowest);
            }

            None => self.heat.forget(),
        }
    }

    pub fn activate(&mut self, given: &Given<'_>) {
        self.heat
            .activate(given.text("EXTRUDER").map(Cow::into_owned));
        self.motion.change_the_extruder();
        self.counting.begin_anew();
    }

    pub fn wait(&mut self, given: &Given<'_>, notes: &mut Notes) {
        let Some(milliseconds) = given.number("P").known() else {
            return;
        };

        if !self.heat.is_the_nozzle_hot(heat::HOT_ENOUGH_TO_OOZE) {
            return;
        }

        self.stood_still += milliseconds.max(0.0) / MILLISECONDS;

        if self.stood_still > LONG_TO_STAND_STILL {
            notes.add(
                Problem::HotAndStill {
                    seconds: self.stood_still,
                },
                self.at_most,
                given.range(),
            );
        }
    }

    pub fn push_filament(&mut self, pushed: f64, given: &Given<'_>, notes: &mut Notes) {
        let Some(extruder) = self.heat.active().map(str::to_owned) else {
            return;
        };

        let limits = self.limits();

        let needed = limits
            .and_then(|limits| limits.heater(&extruder)?.extruder)
            .map(|extruder| extruder.coldest);

        if limits.is_some() && needed.is_none_or(|needed| needed <= 0.0) {
            return;
        }

        let enough = needed.unwrap_or(COLDEST_WHERE_NOTHING_IS_KNOWN);

        let Some(cold) = self.heat.push(pushed, enough) else {
            return;
        };

        let (problem, certainty) = match cold {
            Cold::NeverHeated => (
                Problem::PushesColdFilament {
                    extruder,
                    asked: None,
                    needed,
                },
                Certainty::Possible,
            ),
            Cold::TooLittle { asked, is_certain } => (
                Problem::PushesColdFilament {
                    extruder,
                    asked: Some(asked),
                    needed,
                },
                if is_certain && needed.is_some() {
                    self.at_most
                } else {
                    Certainty::Possible
                },
            ),
            Cold::NotWaitedFor { asked } => (
                Problem::PushesWithoutWaiting { extruder, asked },
                Certainty::Possible,
            ),
            Cold::CoolingDown => (
                Problem::PrintsWhileCooling { extruder },
                Certainty::Possible,
            ),
        };

        notes.add(problem, certainty, given.range());
    }
}

fn beyond_reason(heater: &str) -> f64 {
    if is_extruder(heater) {
        NO_NOZZLE_IS_HOTTER
    } else if heater == BED {
        NO_BED_IS_HOTTER
    } else {
        NOTHING_ELSE_IS_HOTTER
    }
}

fn short_name(name: impl AsRef<str>) -> String {
    let name = name.as_ref();

    name.strip_prefix(GENERIC_HEATER).unwrap_or(name).to_owned()
}
