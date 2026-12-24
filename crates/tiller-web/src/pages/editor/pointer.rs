use std::time::Duration;

const MAIN_BUTTON: i16 = 0;
const SECONDARY_BUTTON: i16 = 2;
const SAME_PLACE: f64 = 24.0;
const SAME_PRESS: Duration = Duration::from_millis(400);
const A_MOVE: f64 = 4.0;
const DYING_DOWN: f64 = 325.0;
const SLOWEST: f64 = 0.05;
const FASTEST: f64 = 8.0;
const RESTED: f64 = 60.0;
const WEIGHT_OF_THE_LAST: f64 = 0.7;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spot {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Presses {
    last: Option<(Spot, Duration)>,
    count: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Chosen {
    #[default]
    Place,
    Word,
    Line,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Grip {
    #[default]
    Nothing,

    Selecting {
        pointer: i32,
        began: Spot,
        now: Spot,
        has_moved: bool,
    },

    Finger(Finger),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Finger {
    pub pointer: i32,
    pub began: Spot,
    pub last: f64,
    pub last_moved: Duration,
    pub speed: f64,
    pub has_moved: bool,
}

impl Spot {
    pub fn is_far_from(self, other: Self, distance: f64) -> bool {
        (self.x - other.x).hypot(self.y - other.y) > distance
    }
}

impl Presses {
    pub fn press(&mut self, at: Spot, now: Duration) -> Chosen {
        let follows = self.last.is_some_and(|(place, moment)| {
            !at.is_far_from(place, SAME_PLACE) && now.saturating_sub(moment) <= SAME_PRESS
        });

        self.count = if follows { self.count + 1 } else { 0 };
        self.last = Some((at, now));

        match self.count % 3 {
            0 => Chosen::Place,
            1 => Chosen::Word,
            _ => Chosen::Line,
        }
    }
}

impl Grip {
    pub fn selecting(pointer: i32, at: Spot) -> Self {
        Self::Selecting {
            pointer,
            began: at,
            now: at,
            has_moved: false,
        }
    }

    pub fn selects_up_to(&mut self, at: Spot) -> bool {
        match self {
            Self::Selecting {
                began,
                now,
                has_moved,
                ..
            } => {
                *now = at;
                *has_moved |= at.is_far_from(*began, A_MOVE);
                *has_moved
            }

            _ => false,
        }
    }
}

impl Finger {
    pub fn down(pointer: i32, at: Spot, now: Duration) -> Self {
        Self {
            pointer,
            began: at,
            last: at.y,
            last_moved: now,
            speed: 0.0,
            has_moved: false,
        }
    }

    pub fn moved_by(&mut self, at: Spot, now: Duration) -> f64 {
        if !self.has_moved && !at.is_far_from(self.began, 2.0 * A_MOVE) {
            return 0.0;
        }

        let by = self.last - at.y;
        let took = milliseconds(now.saturating_sub(self.last_moved)).max(1.0);

        self.speed = by / took * WEIGHT_OF_THE_LAST + self.speed * (1.0 - WEIGHT_OF_THE_LAST);
        self.last = at.y;
        self.last_moved = now;
        self.has_moved = true;
        by
    }

    pub fn speed_when_let_go(&self, now: Duration) -> f64 {
        let has_rested = milliseconds(now.saturating_sub(self.last_moved)) > RESTED;

        if has_rested || !self.has_moved {
            0.0
        } else {
            self.speed
        }
    }
}

pub fn asks_for_the_menu(button: i16, ctrl: bool, is_a_mac: bool) -> bool {
    button == SECONDARY_BUTTON || (button == MAIN_BUTTON && ctrl && is_a_mac)
}

pub fn milliseconds(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

pub fn coast(speed: f64, passed: Duration) -> Option<(f64, f64)> {
    if speed.abs() < SLOWEST {
        return None;
    }

    let speed = speed.clamp(-FASTEST, FASTEST);
    let left = (-milliseconds(passed) / DYING_DOWN).exp();

    Some((speed * DYING_DOWN * (1.0 - left), speed * left))
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERE: Spot = Spot { x: 100.0, y: 40.0 };

    fn at(milliseconds: u64) -> Duration {
        Duration::from_millis(milliseconds)
    }

    #[test]
    fn a_second_press_takes_the_word_a_third_the_line_and_one_elsewhere_begins_anew() {
        let mut presses = Presses::default();
        let elsewhere = Spot { x: 200.0, y: 40.0 };

        assert_eq!(presses.press(HERE, at(0)), Chosen::Place);
        assert_eq!(presses.press(HERE, at(200)), Chosen::Word);
        assert_eq!(presses.press(HERE, at(400)), Chosen::Line);
        assert_eq!(presses.press(HERE, at(600)), Chosen::Place);
        assert_eq!(presses.press(elsewhere, at(700)), Chosen::Place);
        assert_eq!(presses.press(elsewhere, at(1700)), Chosen::Place);
    }

    #[test]
    fn the_right_button_asks_for_the_menu_and_on_a_mac_so_does_ctrl_with_the_left() {
        assert!(asks_for_the_menu(2, false, false));
        assert!(asks_for_the_menu(0, true, true));
        assert!(!asks_for_the_menu(0, true, false));
        assert!(!asks_for_the_menu(0, false, true));
        assert!(!asks_for_the_menu(1, false, false));
    }

    #[test]
    fn a_hand_that_trembles_selects_nothing() {
        let mut grip = Grip::selecting(1, HERE);

        assert!(!grip.selects_up_to(Spot { x: 102.0, y: 41.0 }));
        assert!(grip.selects_up_to(Spot { x: 110.0, y: 41.0 }));
        assert!(grip.selects_up_to(HERE));
    }

    #[test]
    fn a_finger_that_only_taps_scrolls_nothing() {
        let mut finger = Finger::down(1, HERE, at(0));

        let trembled = finger.moved_by(Spot { x: 103.0, y: 42.0 }, at(20));

        assert_eq!(trembled.to_bits(), 0.0_f64.to_bits());
        assert!(!finger.has_moved);
        assert_eq!(
            finger.speed_when_let_go(at(30)).to_bits(),
            0.0_f64.to_bits()
        );
    }

    #[test]
    fn a_text_that_was_flung_goes_on_and_comes_to_rest() {
        let mut finger = Finger::down(1, HERE, at(0));
        let mut speed;
        let mut frames = 0;

        for step in 1..=5_u32 {
            finger.moved_by(
                Spot {
                    x: 100.0,
                    y: 40.0 - 3.0 * f64::from(step),
                },
                at(16 * u64::from(step)),
            );
        }

        speed = finger.speed_when_let_go(at(90));

        assert!(speed > 0.0);

        while let Some((_, left)) = coast(speed, at(16)) {
            assert!(left < speed);

            speed = left;
            frames += 1;
        }

        assert!((20..300).contains(&frames), "{frames}");
        assert!(finger.speed_when_let_go(at(500)).abs() < f64::EPSILON);
    }
}
