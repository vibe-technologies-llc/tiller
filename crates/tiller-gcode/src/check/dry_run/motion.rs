use std::{borrow::Cow, collections::BTreeMap};

use crate::check::{
    given::{Amount, Given},
    problem::Axis,
};

pub const E: usize = 3;
pub const Z: usize = 2;

const LETTERS: [&str; 4] = ["X", "Y", "Z", "E"];
const ADJUSTMENTS: [&str; 4] = ["X_ADJUST", "Y_ADJUST", "Z_ADJUST", "E_ADJUST"];

const SECONDS_IN_A_MINUTE: f64 = 60.0;
const SPEED_TO_BEGIN_WITH: f64 = 25.0 * SECONDS_IN_A_MINUTE;
const MOST_SAVED_STATES: usize = 32;
const UNNAMED_STATE: &str = "default";
const LEAST_DISTANCE: f64 = 1e-6;

type Place = [Option<f64>; 4];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Homed {
    NotInTheFile,
    Unknown,
    Yes,
    No,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Modes {
    base: Place,
    base_is_the_callers: [bool; 3],
    shift: Place,
    are_places: Option<bool>,
    are_totals: Option<bool>,
    speed: Option<f64>,
    speed_factor: Option<f64>,
    flow: Option<f64>,
}

impl Modes {
    const TO_BEGIN_WITH: Self = Self {
        base: [Some(0.0); 4],
        base_is_the_callers: [false; 3],
        shift: [Some(0.0); 4],
        are_places: Some(true),
        are_totals: Some(true),
        speed: Some(SPEED_TO_BEGIN_WITH),
        speed_factor: Some(1.0),
        flow: Some(1.0),
    };

    const PRESUMED: Self = Self {
        base: [None; 4],
        base_is_the_callers: [true; 3],
        are_totals: None,
        speed: None,
        ..Self::TO_BEGIN_WITH
    };

    const UNKNOWN: Self = Self {
        base: [None; 4],
        base_is_the_callers: [false; 3],
        shift: [None; 4],
        are_places: None,
        are_totals: None,
        speed: None,
        speed_factor: None,
        flow: None,
    };
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Saved {
    modes: Modes,
    at: Place,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pushed {
    Nothing,
    Unknown,
    Is(f64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Travel {
    pub from: Place,
    pub to: Place,
    pub pushed: Pushed,
    pub total: Option<f64>,
    is_named: [bool; 3],
}

impl Travel {
    pub fn moves(&self, axis: Axis) -> bool {
        let axis = axis as usize;

        self.is_named[axis]
            && self.from[axis]
                .zip(self.to[axis])
                .is_none_or(|(from, to)| (to - from).abs() > LEAST_DISTANCE)
    }

    pub fn moves_over_the_bed(&self) -> bool {
        self.moves(Axis::X) || self.moves(Axis::Y)
    }

    pub fn start(&self) -> Option<[f64; 2]> {
        Some([self.from[0]?, self.from[1]?])
    }

    pub fn end(&self) -> Option<[f64; 2]> {
        Some([self.to[0]?, self.to[1]?])
    }

    pub fn climb(&self) -> Option<f64> {
        if !self.moves(Axis::Z) {
            return Some(0.0);
        }

        Some(self.to[Z]? - self.from[Z]?)
    }
}

#[derive(Debug)]
pub struct Motion {
    at: Place,
    modes: Modes,
    saved: BTreeMap<String, Saved>,
    pub homed: [Homed; 3],
    pub is_level: bool,
    pub is_sure: bool,
}

impl Motion {
    pub fn at_the_start_of_a_file() -> Self {
        Self {
            at: [None, None, None, Some(0.0)],
            modes: Modes::TO_BEGIN_WITH,
            saved: BTreeMap::new(),
            homed: [Homed::NotInTheFile; 3],
            is_level: true,
            is_sure: true,
        }
    }

    pub fn unknown() -> Self {
        Self {
            at: [None; 4],
            modes: Modes::PRESUMED,
            saved: BTreeMap::new(),
            homed: [Homed::Unknown; 3],
            is_level: true,
            is_sure: false,
        }
    }

    pub fn forget(&mut self) {
        self.at = [None; 4];
        self.saved.clear();
        self.homed = [Homed::Unknown; 3];
        self.is_sure = false;

        self.modes.base[E] = None;
        self.modes.are_totals = None;
        self.modes.speed = None;
    }

    pub fn lose_the_place(&mut self) {
        self.at[..E].fill(None);
    }

    pub fn place(&self) -> Option<[f64; 2]> {
        Some([self.at[0]?, self.at[1]?])
    }

    pub fn shift_of_z(&self) -> Option<f64> {
        self.modes.shift[Z]
    }

    pub fn takes_places(&self) -> Option<bool> {
        self.modes.are_places
    }

    pub fn takes_totals(&self) -> Option<bool> {
        Some(self.modes.are_places? && self.modes.are_totals?)
    }

    pub fn speed(&self) -> Option<f64> {
        Some(self.modes.speed? * self.modes.speed_factor? / SECONDS_IN_A_MINUTE)
    }

    pub fn set_places(&mut self, are_places: bool) {
        self.modes.are_places = Some(are_places);

        if are_places {
            self.presume_the_caller_moved_no_origin();
        }
    }

    fn presume_the_caller_moved_no_origin(&mut self) {
        for axis in 0..E {
            if self.modes.base_is_the_callers[axis] {
                self.modes.base[axis] = self.modes.shift[axis];
            }
        }
    }

    pub fn set_totals(&mut self, are_totals: bool) {
        self.modes.are_totals = Some(are_totals);
    }

    pub fn switch_motors_off(&mut self) {
        self.homed = [Homed::No; 3];
    }

    pub fn home(&mut self, axes: [bool; 3], others_stay: bool) {
        for (axis, is_homed) in axes.into_iter().enumerate() {
            if is_homed {
                self.at[axis] = None;
                self.modes.base[axis] = self.modes.shift[axis];
                self.homed[axis] = Homed::Yes;
            } else if !others_stay {
                self.at[axis] = None;
                self.homed[axis] = Homed::Unknown;
            }
        }
    }

    pub fn travel(&mut self, given: &Given<'_>) -> Travel {
        let from = self.at;
        let mut is_named = [false; 3];
        let mut pushed = Pushed::Nothing;
        let mut total = None;

        for word in &given.statement.words {
            let [letter] = given.line[word.name.clone()] else {
                continue;
            };

            let value = || given.number_in(word).known();

            match letter.to_ascii_uppercase() {
                b'X' => self.go(0, value(), &mut is_named),
                b'Y' => self.go(1, value(), &mut is_named),
                b'Z' => self.go(Z, value(), &mut is_named),

                b'E' => {
                    total = value().filter(|_| self.takes_totals() == Some(true));
                    pushed = self.push(value());
                }

                b'F' => self.modes.speed = value(),
                _ => {}
            }
        }

        Travel {
            from,
            to: self.at,
            pushed,
            total,
            is_named,
        }
    }

    fn go(&mut self, axis: usize, value: Option<f64>, is_named: &mut [bool; 3]) {
        is_named[axis] = true;

        self.at[axis] = match self.modes.are_places {
            Some(true) => value.zip(self.modes.base[axis]),
            Some(false) => value.zip(self.at[axis]),
            None => None,
        }
        .map(|(value, from)| value + from);
    }

    fn push(&mut self, value: Option<f64>) -> Pushed {
        let Some((value, are_totals)) = value
            .zip(self.modes.flow)
            .map(|(value, flow)| value * flow)
            .zip(self.takes_totals())
        else {
            self.at[E] = None;
            self.modes.base[E] = None;
            return Pushed::Unknown;
        };

        if !are_totals {
            self.at[E] = self.at[E].map(|at| at + value);
            return Pushed::Is(value);
        }

        let before = self.at[E].filter(|_| self.modes.base[E].is_some());
        let to = value + *self.modes.base[E].get_or_insert(0.0);

        self.at[E] = Some(to);

        before.map_or(Pushed::Unknown, |before| Pushed::Is(to - before))
    }

    pub fn rebase(&mut self, given: &Given<'_>) {
        let given = LETTERS.map(|letter| given.number(letter));

        if given == [Amount::Absent; 4] {
            self.modes.base = self.at;
            self.modes.base_is_the_callers = [false; 3];
            return;
        }

        for (axis, amount) in given.into_iter().enumerate() {
            let value = match amount {
                Amount::Absent => continue,
                Amount::Unknown => None,
                Amount::Is(value) if axis == E => self.modes.flow.map(|flow| value * flow),
                Amount::Is(value) => Some(value),
            };

            if axis == E {
                if value.is_some() {
                    self.at[E].get_or_insert(0.0);
                }
            } else {
                self.modes.base_is_the_callers[axis] = false;
            }

            self.modes.base[axis] = self.at[axis].zip(value).map(|(at, value)| at - value);
        }
    }

    pub fn shift(&mut self, given: &Given<'_>) {
        let goes_there = given.number("MOVE").or(0.0);

        for axis in 0..=E {
            let before = self.modes.shift[axis];

            let after = match (given.number(LETTERS[axis]), given.number(ADJUSTMENTS[axis])) {
                (Amount::Absent, Amount::Absent) => continue,
                (Amount::Absent, adjusted) => adjusted
                    .known()
                    .zip(before)
                    .map(|(adjusted, before)| before + adjusted),
                (set, _) => set.known(),
            };

            let difference = after.zip(before).map(|(after, before)| after - before);
            let moved = |place: Option<f64>| {
                place
                    .zip(difference)
                    .map(|(place, difference)| place + difference)
            };

            self.modes.base[axis] = moved(self.modes.base[axis]);
            self.modes.shift[axis] = after;

            match goes_there {
                Amount::Is(0.0) => {}
                Amount::Is(_) => self.at[axis] = moved(self.at[axis]),
                Amount::Absent | Amount::Unknown => self.at[axis] = None,
            }
        }
    }

    pub fn set_speed_factor(&mut self, percent: Amount) {
        self.modes.speed_factor = percent.or(100.0).known().map(|percent| percent / 100.0);
    }

    pub fn set_flow(&mut self, percent: Amount) {
        let after = percent.or(100.0).known().map(|percent| percent / 100.0);

        let change = after
            .zip(self.modes.flow)
            .map(|(after, before)| after / before);

        self.modes.base[E] = self.at[E]
            .zip(self.modes.base[E])
            .zip(change)
            .map(|((at, base), change)| at - (at - base) * change);
        self.modes.flow = after;
    }

    pub fn change_the_extruder(&mut self) {
        self.at[E] = Some(0.0);
        self.modes.base[E] = Some(0.0);
        self.modes.flow = Some(1.0);
    }

    pub fn save(&mut self, given: &Given<'_>) {
        let Some(name) = name_of_the_state(given) else {
            return;
        };

        if self.saved.len() >= MOST_SAVED_STATES {
            self.saved.clear();
        }

        self.saved.insert(
            name,
            Saved {
                modes: self.modes,
                at: self.at,
            },
        );
    }

    pub fn restore(&mut self, given: &Given<'_>) {
        let saved = name_of_the_state(given).and_then(|name| self.saved.get(&name));

        let Some(Saved { modes, at }) = saved.copied() else {
            self.modes = Modes::UNKNOWN;
            self.lose_the_place();
            self.is_sure = false;
            return;
        };

        let pushed_since = self.at[E].zip(at[E]).map(|(now, then)| now - then);

        self.modes = modes;
        self.modes.base[E] = modes.base[E]
            .zip(pushed_since)
            .map(|(base, pushed)| base + pushed);

        match given.number("MOVE").or(0.0) {
            Amount::Is(0.0) => {}
            Amount::Is(_) => self.at[..E].copy_from_slice(&at[..E]),
            Amount::Absent | Amount::Unknown => self.lose_the_place(),
        }
    }
}

fn name_of_the_state(given: &Given<'_>) -> Option<String> {
    match given.word("NAME") {
        None => Some(UNNAMED_STATE.to_owned()),
        Some(_) => given.text("NAME").map(Cow::into_owned),
    }
}
