use crate::{
    Axis, Step,
    step::{ACROSS_THE_BED, FILAMENT, OFFSETS, UP_AND_DOWN},
};

const USUAL_ACROSS_THE_BED: usize = 2;
const USUAL_UP_AND_DOWN: usize = 2;
const USUAL_OFFSET: usize = 1;
const USUAL_LENGTH: usize = 2;

#[derive(Clone, Debug, PartialEq)]
pub struct Strides {
    pub label: &'static str,
    pub all: Vec<Stride>,
    pub usual: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stride {
    pub shown: String,
    pub back: Step,
    pub forth: Step,
}

impl Strides {
    pub fn along(axis: Axis) -> Self {
        let steps = Step::along(axis);

        match axis {
            Axis::X | Axis::Y => Self {
                label: "Step of X and Y, mm",
                all: paired(&ACROSS_THE_BED, steps),
                usual: USUAL_ACROSS_THE_BED,
            },

            Axis::Z => Self {
                label: "Step of Z, mm",
                all: paired(&UP_AND_DOWN, steps),
                usual: USUAL_UP_AND_DOWN,
            },
        }
    }

    pub fn of_the_z_offset() -> Self {
        Self {
            label: "Step of the Z offset, mm",
            all: named(
                paired(&OFFSETS, Step::of_the_z_offset()),
                "Closer",
                "Farther",
            ),
            usual: USUAL_OFFSET,
        }
    }

    pub fn of_filament() -> Self {
        let back_and_forth = Step::retracting()
            .into_iter()
            .rev()
            .chain(Step::extruding())
            .collect();

        Self {
            label: "Length of filament, mm",
            all: named(paired(&FILAMENT, back_and_forth), "Retract", "Extrude"),
            usual: USUAL_LENGTH,
        }
    }

    pub fn sizes(&self) -> Vec<String> {
        self.all.iter().map(|stride| stride.shown.clone()).collect()
    }
}

fn paired(sizes: &[f64], mut from_back_to_forth: Vec<Step>) -> Vec<Stride> {
    let forth = from_back_to_forth.split_off(sizes.len());
    let back = from_back_to_forth.into_iter().rev();

    sizes
        .iter()
        .zip(back.zip(forth))
        .map(|(size, (back, forth))| Stride {
            shown: size.to_string(),
            back,
            forth,
        })
        .collect()
}

fn named(strides: Vec<Stride>, back: &str, forth: &str) -> Vec<Stride> {
    strides
        .into_iter()
        .map(|stride| Stride {
            back: Step {
                shown: back.to_owned(),
                ..stride.back
            },
            forth: Step {
                shown: forth.to_owned(),
                ..stride.forth
            },
            ..stride
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Action;

    fn usual(strides: &Strides) -> Stride {
        strides.all[strides.usual].clone()
    }

    #[test]
    fn a_stride_goes_the_same_length_both_ways() {
        let across = usual(&Strides::along(Axis::X));
        let up = usual(&Strides::along(Axis::Z));

        assert_eq!(across.shown, "10");
        assert_eq!((&*across.back.shown, &*across.forth.shown), ("-10", "+10"));
        assert_eq!(across.back.spoken, "Move X by -10 mm");
        assert_eq!((&*up.back.shown, &*up.forth.shown), ("-1", "+1"));

        for axis in Axis::ALL {
            let steps = Step::along(axis);

            for stride in Strides::along(axis).all {
                assert!(steps.contains(&stride.back), "{stride:?}");
                assert!(steps.contains(&stride.forth), "{stride:?}");
            }
        }
    }

    #[test]
    fn the_z_offset_and_the_filament_go_the_way_their_button_says() {
        let offset = usual(&Strides::of_the_z_offset());
        let filament = usual(&Strides::of_filament());

        assert_eq!(offset.back.shown, "Closer");
        assert_eq!(offset.back.spoken, "Nozzle 0.01 mm closer to the bed");
        assert_eq!(offset.back.action, Action::AdjustZOffset(-0.01));
        assert_eq!(offset.forth.action, Action::AdjustZOffset(0.01));

        assert_eq!(filament.shown, "10");
        assert_eq!(filament.back.shown, "Retract");
        assert_eq!(filament.back.action, Step::retracting()[2].action);
        assert_eq!(filament.forth.action, Step::extruding()[2].action);
    }
}
