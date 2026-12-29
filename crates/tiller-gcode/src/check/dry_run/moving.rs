use super::{
    DryRun,
    motion::{Pushed, Travel, Z},
};
use crate::{
    check::{
        finding::Certainty,
        given::{Amount, Given},
        limits::{Area, Ends, ExtruderLimits, HomingOfZ},
        notes::Notes,
        own_tests::OwnTest,
        problem::{ArcTrouble, Axis, Problem},
    },
    motion::Stroke,
};

const ROUNDING: f64 = 1e-4;
const ENOUGH_FASTER: f64 = 1.001;
const NO_FILAMENT: f64 = 1e-9;

const TOUCHING_THE_BED: f64 = 0.05;
const FAST: f64 = 20.0;
const LONG_ENOUGH_TO_SCRATCH: f64 = 5.0;
const LONG_ENOUGH_TO_KNOCK: f64 = 2.0;
const LESS_THAN_THIS_IS_NO_PRINT: f64 = 2.0;
const HIGHER_THAN_A_LAYER: f64 = 1.0;

const AT_ONE_PLACE: [&str; 7] = [
    "CARTOGRAPHER_ESTIMATE_BACKLASH",
    "CARTOGRAPHER_SCAN_ACCURACY",
    "CARTOGRAPHER_SCAN_PROBE",
    "CARTOGRAPHER_TOUCH_ACCURACY",
    "CARTOGRAPHER_TOUCH_PROBE",
    "PROBE",
    "PROBE_ACCURACY",
];

impl DryRun<'_> {
    pub fn go_straight(&mut self, given: &Given<'_>, notes: &mut Notes) {
        if self.is_without_speed(given, notes) {
            return;
        }

        let travel = self.motion.travel(given);
        let stroke = travel
            .end()
            .map(|end| Stroke::straight(travel.start(), end));

        self.moved(&travel, stroke, given, notes);
    }

    pub fn go_around(&mut self, given: &Given<'_>, clockwise: bool, notes: &mut Notes) {
        if let Some(trouble) = self.trouble_with_an_arc(given) {
            notes.add(Problem::ArcRefused(trouble), self.at_most, given.range());
            return;
        }

        if self.is_without_speed(given, notes) {
            return;
        }

        let travel = self.motion.travel(given);

        let centre = [given.number("I").or(0.0), given.number("J").or(0.0)].map(Amount::known);
        let ends = travel.start().zip(travel.end());

        let stroke = match (centre, ends) {
            ([Some(i), Some(j)], Some((start, end))) if self.motion.is_level => {
                Some(Stroke::around(start, end, [i, j], clockwise))
            }

            _ => None,
        };

        self.moved(&travel, stroke, given, notes);
    }

    fn is_without_speed(&self, given: &Given<'_>, notes: &mut Notes) -> bool {
        let is_refused = given.number("F").known().is_some_and(|speed| speed <= 0.0);

        if is_refused && let Some(word) = given.word("F") {
            notes.add(
                Problem::NoSpeed {
                    written: given.shown(&word.value),
                },
                self.at_most,
                word.range.clone(),
            );
        }

        is_refused
    }

    fn trouble_with_an_arc(&self, given: &Given<'_>) -> Option<ArcTrouble> {
        if self.motion.takes_places() == Some(false) {
            return Some(ArcTrouble::AfterRelative);
        }

        if given.number("R") != Amount::Absent {
            return Some(ArcTrouble::Radius);
        }

        let has_no_centre = ["I", "J", "K"]
            .iter()
            .all(|letter| given.number(letter).or(0.0) == Amount::Is(0.0));

        has_no_centre.then_some(ArcTrouble::NoCentre)
    }

    fn moved(
        &mut self,
        travel: &Travel,
        stroke: Option<Stroke>,
        given: &Given<'_>,
        notes: &mut Notes,
    ) {
        let is_an_arc = stroke.as_ref().is_some_and(Stroke::is_an_arc);
        let is_moving = is_an_arc || Axis::ALL.iter().any(|axis| travel.moves(*axis));

        if is_moving {
            self.stood_still = 0.0;

            for axis in Axis::ALL {
                if travel.moves(axis) {
                    self.needs_homing(axis, given, notes);
                }
            }

            self.stay_in_reach(travel, stroke.as_ref(), given, notes);
            self.stay_off_the_bed(travel, given, notes);
            self.stay_off_the_print(travel, given, notes);
            self.keep_the_speed(given, notes);
        }

        if travel.pushed != Pushed::Nothing {
            self.push(travel, stroke.as_ref(), given, notes);
        }
    }

    fn stay_in_reach(
        &self,
        travel: &Travel,
        stroke: Option<&Stroke>,
        given: &Given<'_>,
        notes: &mut Notes,
    ) {
        let Some(limits) = self.limits() else { return };

        match limits.area {
            Area::Unknown => {}

            Area::Circle(radius) => {
                let distance = travel
                    .end()
                    .filter(|_| travel.moves_over_the_bed())
                    .into_iter()
                    .chain(
                        stroke
                            .filter(|stroke| stroke.is_an_arc())
                            .into_iter()
                            .flat_map(Stroke::extremes),
                    )
                    .map(|[x, y]| x.hypot(y))
                    .fold(0.0, f64::max);

                if distance > radius + ROUNDING {
                    notes.add(
                        Problem::LeavesTheCircle { distance, radius },
                        self.where_it_is(),
                        given.range(),
                    );
                }
            }

            Area::Rectangle(ends) => {
                let is_an_arc = stroke.is_some_and(Stroke::is_an_arc);

                for (axis, ends) in [Axis::X, Axis::Y].into_iter().zip(ends) {
                    if is_an_arc {
                        for point in stroke.into_iter().flat_map(Stroke::extremes) {
                            self.stay_on_the_axis(axis, point[axis as usize], ends, given, notes);
                        }
                    } else if travel.moves(axis)
                        && let Some(to) = travel.to[axis as usize]
                    {
                        self.stay_on_the_axis(axis, to, ends, given, notes);
                    }
                }
            }
        }

        if travel.moves(Axis::Z)
            && let Some(to) = travel.to[Z]
        {
            self.stay_on_the_axis(Axis::Z, to, limits.height, given, notes);
        }
    }

    fn stay_on_the_axis(
        &self,
        axis: Axis,
        to: f64,
        ends: Ends,
        given: &Given<'_>,
        notes: &mut Notes,
    ) {
        let passed = ends
            .lowest
            .filter(|lowest| to < lowest - ROUNDING)
            .or(ends.highest.filter(|highest| to > highest + ROUNDING));

        if let Some(end) = passed {
            notes.add(
                Problem::LeavesTheAxis { axis, to, end },
                self.where_it_is(),
                given.range_of(axis.letter()),
            );
        }
    }

    fn stay_off_the_bed(&self, travel: &Travel, given: &Given<'_>, notes: &mut Notes) {
        let Some((to, shift)) = travel.to[Z].zip(self.motion.shift_of_z()) else {
            return;
        };

        let height = to - shift;
        let goes_down = travel.moves(Axis::Z);

        if goes_down {
            self.compare_height_with_the_owners(height, given, notes);
        }

        let is_refused = self
            .limits()
            .and_then(|limits| limits.height.lowest)
            .is_some_and(|lowest| to < lowest - ROUNDING);

        if goes_down && height < -ROUNDING && !is_refused {
            notes.add(
                Problem::IntoTheBed { height },
                self.where_it_is(),
                given.range_of("Z"),
            );
        }

        let is_low = |place: Option<f64>| {
            place.is_some_and(|place| (-ROUNDING..TOUCHING_THE_BED).contains(&(place - shift)))
        };

        let is_long = distance_over_the_bed(travel).is_some_and(|d| d > LONG_ENOUGH_TO_SCRATCH);
        let is_fast = self.motion.speed().is_some_and(|speed| speed >= FAST);
        let is_empty = !matches!(travel.pushed, Pushed::Is(pushed) if pushed > NO_FILAMENT);

        if is_low(travel.from[Z]) && is_low(travel.to[Z]) && is_long && is_fast && is_empty {
            notes.add(
                Problem::ScrapesTheBed {
                    height: height.max(0.0),
                },
                self.where_it_is(),
                given.range(),
            );
        }
    }

    fn compare_height_with_the_owners(&self, height: f64, given: &Given<'_>, notes: &mut Notes) {
        let broken = notes
            .tests
            .own
            .iter()
            .find(
                |test| matches!(test, OwnTest::HeightAtLeast(lowest) if height < lowest - ROUNDING),
            )
            .cloned();

        if let Some(test) = broken {
            notes.add(
                Problem::OwnTestFailed {
                    test,
                    found: Some(height),
                },
                self.where_it_is(),
                given.range_of("Z"),
            );
        }
    }

    fn stay_off_the_print(&self, travel: &Travel, given: &Given<'_>, notes: &mut Notes) {
        if self.printed.highest() <= LESS_THAN_THIS_IS_NO_PRINT
            || matches!(travel.pushed, Pushed::Is(pushed) if pushed > NO_FILAMENT)
        {
            return;
        }

        let Some(((start, end), (from, to))) = travel
            .start()
            .zip(travel.end())
            .zip(travel.from[Z].zip(travel.to[Z]))
        else {
            return;
        };

        let is_long = (end[0] - start[0]).hypot(end[1] - start[1]) > LONG_ENOUGH_TO_KNOCK;
        let is_straight_down = !travel.moves_over_the_bed() && to < from;

        if !is_long && !is_straight_down {
            return;
        }

        let height = if is_long { from.max(to) } else { to };

        if self.printed.highest() <= height + HIGHER_THAN_A_LAYER {
            return;
        }

        let printed = self.printed.highest_between(start, end);

        if printed > height + HIGHER_THAN_A_LAYER {
            notes.add(
                Problem::ThroughThePrint { height, printed },
                Certainty::Possible,
                given.range(),
            );
        }
    }

    fn keep_the_speed(&self, given: &Given<'_>, notes: &mut Notes) {
        let Some(asked) = self.motion.speed() else {
            return;
        };

        if let Some(fastest) = self
            .fastest
            .filter(|fastest| asked > fastest * ENOUGH_FASTER)
        {
            notes.add(
                Problem::TooFast { asked, fastest },
                self.at_most,
                given.range(),
            );
        }

        let broken = notes
            .tests
            .own
            .iter()
            .find(|test| {
                matches!(test, OwnTest::SpeedAtMost(fastest) if asked > fastest * ENOUGH_FASTER)
            })
            .cloned();

        if let Some(test) = broken {
            notes.add(
                Problem::OwnTestFailed {
                    test,
                    found: Some(asked),
                },
                self.at_most,
                given.range(),
            );
        }
    }

    fn push(
        &mut self,
        travel: &Travel,
        stroke: Option<&Stroke>,
        given: &Given<'_>,
        notes: &mut Notes,
    ) {
        let Pushed::Is(pushed) = travel.pushed else {
            return;
        };

        let is_drawing = travel.moves_over_the_bed() || stroke.is_some_and(Stroke::is_an_arc);

        let length = if is_drawing {
            stroke
                .and_then(Stroke::length)
                .zip(travel.climb())
                .map(|(length, climb)| length.hypot(climb))
        } else {
            Some(0.0)
        };

        if let (Some(total), Some(length)) = (travel.total, length)
            && self.counting.reads_steps_as_totals(total, length)
        {
            notes.add(
                Problem::StepsTakenForTotals,
                Certainty::Possible,
                given.range(),
            );
        }

        if pushed.abs() <= NO_FILAMENT {
            return;
        }

        self.push_filament(pushed, given, notes);

        if let Some(length) = length {
            self.keep_the_amount(pushed, length, stroke, given, notes);
        }

        if pushed > 0.0 && is_drawing {
            self.print_goes_on(notes);
            self.mark(travel, stroke);
        }
    }

    fn keep_the_amount(
        &mut self,
        pushed: f64,
        length: f64,
        stroke: Option<&Stroke>,
        given: &Given<'_>,
        notes: &mut Notes,
    ) {
        if self.motion.takes_totals() == Some(false)
            && self.counting.reads_totals_as_steps(pushed, length)
        {
            notes.add(
                Problem::TotalsTakenForSteps,
                Certainty::Possible,
                given.range_of("E"),
            );
        }

        let Some(ExtruderLimits {
            longest_without_printing: longest,
            largest_line: largest,
            nozzle,
            filament_area,
            ..
        }) = self
            .heat
            .active()
            .and_then(|active| self.limits()?.heater(active)?.extruder)
        else {
            return;
        };

        if length <= 0.0 || pushed < 0.0 {
            if pushed.abs() > longest + ROUNDING {
                notes.add(
                    Problem::TooMuchAtOnce {
                        length: pushed,
                        longest,
                    },
                    self.at_most,
                    given.range_of("E"),
                );
            }

            return;
        }

        let pieces = if stroke.is_some_and(Stroke::is_an_arc) {
            self.limits()
                .map_or(1.0, |limits| (length / limits.piece_of_an_arc).floor())
                .max(1.0)
        } else {
            1.0
        };

        let area = pushed / length * filament_area;
        let most_ignored = nozzle.unwrap_or_default() * largest / filament_area;

        if area > largest * ENOUGH_FASTER && pushed / pieces > most_ignored {
            notes.add(
                Problem::LineTooThick { area, largest },
                self.at_most,
                given.range_of("E"),
            );
        }
    }

    fn mark(&mut self, travel: &Travel, stroke: Option<&Stroke>) {
        let Some(height) = travel.to[Z] else { return };

        if let Some((start, end)) = travel.start().zip(travel.end()) {
            self.printed.mark(start, end, height);
        }

        if let Some(arc) = stroke.filter(|stroke| stroke.is_an_arc()) {
            for point in arc.extremes() {
                self.printed.mark(point, point, height);
            }
        }
    }

    pub fn home(&mut self, given: &Given<'_>, notes: &mut Notes) {
        let named = ["X", "Y", "Z"].map(|axis| given.word(axis).is_some());

        let axes = if named == [false; 3] {
            [true; 3]
        } else {
            named
        };

        let limits = self.limits();

        if axes[Z] {
            let comes_down_at = match limits.map(|limits| limits.homing_of_z) {
                Some(HomingOfZ::Upwards | HomingOfZ::Unknown) => None,
                Some(HomingOfZ::Down { at: Some(at) }) => Some(at),

                Some(HomingOfZ::Down { at: None }) | None => {
                    self.motion.place().filter(|_| !axes[0] && !axes[1])
                }
            };

            self.come_down_at(comes_down_at, given, notes);
        }

        self.motors_off.clear();
        self.stood_still = 0.0;

        let is_as_klipper_does_it =
            limits.is_none_or(|limits| !limits.has_section("homing_override"));

        self.motion.home(axes, is_as_klipper_does_it);
    }

    pub fn lower_the_head(&mut self, name: &str, given: &Given<'_>, notes: &mut Notes) {
        self.needs_homing(Axis::Z, given, notes);

        if AT_ONE_PLACE.contains(&name) {
            self.come_down_at(self.motion.place(), given, notes);
        } else if self.printed.highest() > LESS_THAN_THIS_IS_NO_PRINT {
            meet_the_print(self.printed.highest(), given, notes);
        }

        self.motion.lose_the_place();
    }

    fn come_down_at(&self, place: Option<[f64; 2]>, given: &Given<'_>, notes: &mut Notes) {
        let printed = place.map_or(0.0, |place| self.printed.highest_around(place));

        if printed > LESS_THAN_THIS_IS_NO_PRINT {
            meet_the_print(printed, given, notes);
        }
    }

    pub fn set_acceleration(&self, given: &Given<'_>, named: &[&str], notes: &mut Notes) {
        let Some(quickest) = self.limits().and_then(|limits| limits.acceleration) else {
            return;
        };

        for name in named {
            let Some(asked) = given
                .number(name)
                .known()
                .filter(|asked| *asked > quickest * ENOUGH_FASTER)
            else {
                continue;
            };

            notes.add(
                Problem::TooQuick { asked, quickest },
                self.at_most,
                given.range_of(name),
            );
        }
    }

    pub fn set_limits(&mut self, given: &Given<'_>, notes: &mut Notes) {
        self.set_acceleration(given, &["ACCEL"], notes);

        let configured = self.limits().and_then(|limits| limits.speed);

        match given.number("VELOCITY") {
            Amount::Absent => {}
            Amount::Unknown => self.fastest = None,

            Amount::Is(asked) => {
                if let Some(configured) =
                    configured.filter(|configured| asked > configured * ENOUGH_FASTER)
                {
                    notes.add(
                        Problem::RaisesTheSpeed { asked, configured },
                        self.at_most,
                        given.range_of("VELOCITY"),
                    );
                }

                self.fastest = configured.map(|_| asked);
            }
        }
    }
}

fn distance_over_the_bed(travel: &Travel) -> Option<f64> {
    let (start, end) = travel.start().zip(travel.end())?;

    Some((end[0] - start[0]).hypot(end[1] - start[1]))
}

fn meet_the_print(printed: f64, given: &Given<'_>, notes: &mut Notes) {
    notes.add(
        Problem::LowersOntoThePrint {
            name: given.name.clone().into_owned(),
            printed,
        },
        Certainty::Possible,
        given.range(),
    );
}
