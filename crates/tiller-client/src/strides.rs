use crate::{
    Axis, Misfit, Printer, Scale, Step,
    step::{ACROSS_THE_BED, FILAMENT, OFFSETS, UP_AND_DOWN},
};

const USUAL_ACROSS_THE_BED: usize = 2;
const USUAL_UP_AND_DOWN: usize = 2;
const USUAL_OFFSET: usize = 1;
const USUAL_LENGTH: usize = 2;

const SHORTEST: f64 = 0.001;
const DECIMALS: usize = 3;
const LARGEST_OFFSET: f64 = 1.0;
const LONGEST_WITHOUT_A_LIMIT: f64 = 1000.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Strides {
    pub label: &'static str,
    pub all: Vec<Stride>,
    pub usual: usize,
    way: Way,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stride {
    pub millimetres: f64,
    pub shown: String,
    pub back: Step,
    pub forth: Step,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    Along(Axis),
    OfTheZOffset,
    OfFilament,
}

impl Strides {
    pub fn along(axis: Axis) -> Self {
        let way = Way::Along(axis);

        match axis {
            Axis::X | Axis::Y => Self::ready(
                "Step of X and Y, mm",
                &ACROSS_THE_BED,
                USUAL_ACROSS_THE_BED,
                way,
            ),

            Axis::Z => Self::ready("Step of Z, mm", &UP_AND_DOWN, USUAL_UP_AND_DOWN, way),
        }
    }

    pub fn of_the_z_offset() -> Self {
        Self::ready(
            "Step of the Z offset, mm",
            &OFFSETS,
            USUAL_OFFSET,
            Way::OfTheZOffset,
        )
    }

    pub fn of_filament() -> Self {
        Self::ready(
            "Length of filament, mm",
            &FILAMENT,
            USUAL_LENGTH,
            Way::OfFilament,
        )
    }

    pub fn sizes(&self) -> Vec<String> {
        self.all.iter().map(|stride| stride.shown.clone()).collect()
    }

    pub fn of_size(&self, millimetres: f64) -> Stride {
        self.way.stride(millimetres)
    }

    pub fn scale(&self, printer: &Printer) -> Scale {
        Scale {
            lowest: SHORTEST,
            highest: self.way.longest(printer),
            step: SHORTEST,
            decimals: DECIMALS,
        }
    }

    fn ready(label: &'static str, sizes: &[f64], usual: usize, way: Way) -> Self {
        Self {
            label,
            all: sizes.iter().map(|size| way.stride(*size)).collect(),
            usual,
            way,
        }
    }
}

impl Way {
    fn stride(self, millimetres: f64) -> Stride {
        let (back, forth) = match self {
            Self::Along(axis) => (Step::by(axis, -millimetres), Step::by(axis, millimetres)),

            Self::OfTheZOffset => (
                Step::offset_by(-millimetres).named("Closer"),
                Step::offset_by(millimetres).named("Farther"),
            ),

            Self::OfFilament => (
                Step::retract(millimetres).named("Retract"),
                Step::extrude(millimetres).named("Extrude"),
            ),
        };

        Stride {
            millimetres,
            shown: millimetres.to_string(),
            back,
            forth,
        }
    }

    fn longest(self, printer: &Printer) -> f64 {
        let known = match self {
            Self::Along(Axis::Z) => Axis::Z.travel(printer),

            Self::Along(Axis::X | Axis::Y) => [Axis::X, Axis::Y]
                .into_iter()
                .filter_map(|axis| axis.travel(printer))
                .reduce(f64::max),

            Self::OfTheZOffset => Some(LARGEST_OFFSET),

            Self::OfFilament => printer
                .active_extruder()
                .and_then(|heater| heater.extruder?.longest),
        };

        known.unwrap_or(LONGEST_WITHOUT_A_LIMIT)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChosenStride {
    strides: Strides,
    text: String,
    stride: Stride,
    problem: Option<String>,
}

impl ChosenStride {
    pub fn usual(strides: Strides) -> Self {
        let stride = strides.all[strides.usual].clone();

        Self {
            text: stride.shown.clone(),
            stride,
            problem: None,
            strides,
        }
    }

    pub fn strides(&self) -> &Strides {
        &self.strides
    }

    pub fn stride(&self) -> &Stride {
        &self.stride
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }

    pub fn ready(&self) -> Option<usize> {
        self.strides
            .all
            .iter()
            .position(|ready| self.problem.is_none() && ready.shown == self.stride.shown)
    }

    pub fn pick(&mut self, ready: usize) {
        if let Some(stride) = self.strides.all.get(ready).cloned() {
            self.take(stride);
        }
    }

    pub fn typed(&mut self, text: String, printer: &Printer) {
        let scale = self.strides.scale(printer);

        match scale.read(&text) {
            Ok(millimetres) => {
                self.stride = self.strides.of_size(scale.rounded(millimetres));
                self.problem = None;
            }

            Err(misfit) => self.problem = Some(explained(misfit, scale)),
        }

        self.text = text;
    }

    pub fn tidy(&mut self) {
        if self.problem.is_none() {
            self.forget();
        }
    }

    pub fn forget(&mut self) {
        self.take(self.stride.clone());
    }

    fn take(&mut self, stride: Stride) {
        self.text.clone_from(&stride.shown);
        self.stride = stride;
        self.problem = None;
    }
}

fn explained(misfit: Misfit, scale: Scale) -> String {
    match misfit {
        Misfit::NotANumber => misfit.to_string(),
        Misfit::TooLow => format!("{misfit} {} mm", scale.lowest),
        Misfit::TooHigh => format!("{misfit} {} mm", scale.highest),
    }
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

    fn printer() -> Printer {
        let status = serde_json::json!({
            "configfile": {"settings": {"extruder": {"max_extrude_only_distance": 60}}},
            "toolhead": {
                "extruder": "extruder",
                "axis_minimum": [0.0, -10.0, 0.0, 0.0],
                "axis_maximum": [250.0, 260.0, 220.0, 0.0]
            },
            "extruder": {"temperature": 210.0, "target": 210.0, "can_extrude": true}
        });
        let mut printer = Printer::default();

        printer.replace(serde_json::from_value(status).unwrap());
        printer
    }

    fn typed(strides: Strides, text: &str) -> ChosenStride {
        let mut chosen = ChosenStride::usual(strides);

        chosen.typed(text.to_owned(), &printer());
        chosen
    }

    #[test]
    fn any_size_can_be_typed_beside_the_ready_ones() {
        let across = typed(Strides::along(Axis::Y), "7,5");
        let offset = typed(Strides::of_the_z_offset(), "0.02");
        let filament = typed(Strides::of_filament(), "42");

        assert_eq!(across.stride().back.spoken, "Move Y by -7.5 mm");
        assert_eq!(across.stride().forth.shown, "+7.5");
        assert_eq!(across.ready(), None);
        assert_eq!(offset.stride().back.action, Action::AdjustZOffset(-0.02));
        assert_eq!(offset.stride().back.shown, "Closer");
        assert_eq!(filament.stride().forth.spoken, "Extrude 42 mm");
    }

    #[test]
    fn a_typed_size_that_is_a_ready_one_is_that_one() {
        let across = typed(Strides::along(Axis::X), "50.0");

        assert_eq!(across.ready(), Some(3));
        assert_eq!(across.stride(), &Strides::along(Axis::X).all[3]);
    }

    #[test]
    fn what_is_no_size_is_told_in_words_and_changes_no_step() {
        for (strides, text, words) in [
            (Strides::along(Axis::X), "ten", "Not a number"),
            (Strides::along(Axis::X), "", "Not a number"),
            (Strides::along(Axis::X), "inf", "Not a number"),
            (Strides::along(Axis::X), "271", "At most 270 mm"),
            (Strides::along(Axis::Z), "221", "At most 220 mm"),
            (Strides::along(Axis::Z), "0", "At least 0.001 mm"),
            (Strides::along(Axis::Z), "-5", "At least 0.001 mm"),
            (Strides::of_the_z_offset(), "1.5", "At most 1 mm"),
            (Strides::of_filament(), "61", "At most 60 mm"),
        ] {
            let usual = usual(&strides);

            let chosen = typed(strides, text);

            assert_eq!(chosen.problem(), Some(words), "{text:?}");
            assert_eq!(chosen.stride(), &usual);
            assert_eq!(chosen.ready(), None);
        }
    }

    #[test]
    fn what_is_no_size_stays_told_until_it_is_forgotten_or_a_ready_one_is_picked() {
        let mut chosen = typed(Strides::of_filament(), "a lot");

        chosen.tidy();

        assert_eq!(chosen.problem(), Some("Not a number"));

        chosen.forget();

        assert_eq!((chosen.text(), chosen.problem()), ("10", None));

        chosen.typed("12.34567".to_owned(), &printer());
        chosen.tidy();

        assert_eq!(chosen.text(), "12.346");

        chosen.pick(4);

        assert_eq!((chosen.text(), chosen.ready()), ("50", Some(4)));
    }
}
