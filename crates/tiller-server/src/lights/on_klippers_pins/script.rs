use std::{collections::BTreeMap, fmt::Write as _};

use tiller_protocol::lights::Rgbw;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Every(Rgbw),
    One { light: usize, colour: Rgbw },
}

pub fn changes_between(lit: &[Rgbw], target: &[Option<Rgbw>]) -> Vec<Change> {
    let one_by_one = target
        .iter()
        .enumerate()
        .filter_map(|(light, colour)| {
            let colour = (*colour)?;

            (lit.get(light) != Some(&colour)).then_some(Change::One { light, colour })
        })
        .collect::<Vec<_>>();

    let Some(whole) = target.iter().copied().collect::<Option<Vec<_>>>() else {
        return one_by_one;
    };
    let Some(ground) = most_frequent_in(&whole) else {
        return one_by_one;
    };

    let from_the_ground = whole.iter().filter(|colour| **colour != ground).count() + 1;

    if one_by_one.len() <= from_the_ground {
        return one_by_one;
    }

    let others = whole
        .into_iter()
        .enumerate()
        .filter(|(_, colour)| *colour != ground)
        .map(|(light, colour)| Change::One { light, colour });

    [Change::Every(ground)].into_iter().chain(others).collect()
}

fn most_frequent_in(colours: &[Rgbw]) -> Option<Rgbw> {
    let mut counted = BTreeMap::<Rgbw, usize>::new();

    for colour in colours {
        *counted.entry(*colour).or_default() += 1;
    }

    counted
        .into_iter()
        .max_by_key(|(_, count)| *count)
        .map(|(colour, _)| colour)
}

pub fn script_of(name: &str, changes: &[Change]) -> String {
    let mut script = String::new();

    for (at, change) in changes.iter().enumerate() {
        let (light, colour) = match change {
            Change::Every(colour) => (None, colour),
            Change::One { light, colour } => (Some(light + 1), colour),
        };
        let [red, green, blue, white] = colour.levels();
        let is_last = at + 1 == changes.len();

        let _ = write!(script, "SET_LED LED={name}");

        if let Some(light) = light {
            let _ = write!(script, " INDEX={light}");
        }

        let _ = writeln!(
            script,
            " RED={red:.4} GREEN={green:.4} BLUE={blue:.4} WHITE={white:.4} SYNC=0 TRANSMIT={}",
            u8::from(is_last)
        );
    }

    script
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Rgbw = Rgbw::rgb(255, 0, 0);
    const BLUE: Rgbw = Rgbw::rgb(0, 0, 255);

    #[test]
    fn only_what_differs_is_set() {
        let lit = [RED, RED, BLUE];

        assert_eq!(changes_between(&lit, &[Some(RED), None, Some(BLUE)]), []);
        assert_eq!(
            changes_between(&lit, &[Some(RED), Some(BLUE), Some(BLUE)]),
            [Change::One {
                light: 1,
                colour: BLUE
            }]
        );
    }

    #[test]
    fn a_strip_that_changes_as_a_whole_takes_one_line_and_one_for_every_other_light() {
        let lit = [RED; 5];

        assert_eq!(
            changes_between(&lit, &[Some(BLUE); 5]),
            [Change::Every(BLUE)]
        );
        assert_eq!(
            changes_between(
                &lit,
                &[
                    Some(BLUE),
                    Some(BLUE),
                    Some(Rgbw::DARK),
                    Some(BLUE),
                    Some(BLUE)
                ]
            ),
            [
                Change::Every(BLUE),
                Change::One {
                    light: 2,
                    colour: Rgbw::DARK
                }
            ]
        );
    }

    #[test]
    fn a_strip_with_a_light_that_is_not_ours_is_never_set_as_a_whole() {
        let target = [Some(BLUE), Some(BLUE), Some(BLUE), None];

        assert_eq!(changes_between(&[RED; 4], &target).len(), 3);
    }

    #[test]
    fn klipper_waits_for_no_move_and_sends_the_colours_once() {
        let script = script_of(
            "case",
            &[
                Change::Every(Rgbw::DARK),
                Change::One {
                    light: 0,
                    colour: Rgbw::from([255, 51, 0, 255]),
                },
            ],
        );

        assert_eq!(
            script,
            "SET_LED LED=case RED=0.0000 GREEN=0.0000 BLUE=0.0000 WHITE=0.0000 SYNC=0 TRANSMIT=0\n\
             SET_LED LED=case INDEX=1 RED=1.0000 GREEN=0.2000 BLUE=0.0000 WHITE=1.0000 SYNC=0 \
             TRANSMIT=1\n"
        );
    }
}
