use tiller_client::{Axis, ChosenStride, Step, Stride, Strides};

use crate::{PrinterControl, ShownButton, ShownScale, connection::View};

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownDial {
    pub control: PrinterControl,
    pub value: f64,
    pub shown: String,
    pub scale: ShownScale,
    pub refused: Option<String>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownStep {
    pub shown: String,
    pub spoken: String,
    pub button: ShownButton,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownStrides {
    pub label: String,
    pub all: Vec<ShownStride>,
    pub usual: u32,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownStride {
    pub shown: String,
    pub back: ShownStep,
    pub forth: ShownStep,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum StrideKind {
    X,
    Y,
    Z,
    ZOffset,
    Filament,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownChosenStride {
    pub stride: ShownStride,
    pub ready: Option<u32>,
    pub problem: Option<String>,
}

impl ShownStrides {
    pub(super) fn of(view: &View, strides: Strides) -> Self {
        Self {
            label: strides.label.to_owned(),
            all: strides
                .all
                .into_iter()
                .map(|stride| ShownStride::of(view, stride))
                .collect(),
            usual: u32::try_from(strides.usual).unwrap_or_default(),
        }
    }
}

impl ShownStride {
    fn of(view: &View, stride: Stride) -> Self {
        Self {
            shown: stride.shown,
            back: ShownStep::of(view, stride.back),
            forth: ShownStep::of(view, stride.forth),
        }
    }
}

impl ShownStep {
    fn of(view: &View, step: Step) -> Self {
        Self {
            shown: step.shown,
            spoken: step.spoken,
            button: view.button(step.action),
        }
    }

    pub(super) fn all(view: &View, steps: Vec<Step>) -> Vec<Self> {
        steps.into_iter().map(|step| Self::of(view, step)).collect()
    }
}

impl StrideKind {
    fn strides(self) -> Strides {
        match self {
            Self::X => Strides::along(Axis::X),
            Self::Y => Strides::along(Axis::Y),
            Self::Z => Strides::along(Axis::Z),
            Self::ZOffset => Strides::of_the_z_offset(),
            Self::Filament => Strides::of_filament(),
        }
    }
}

impl ShownChosenStride {
    pub(crate) fn of(view: &View, kind: StrideKind, text: String) -> Self {
        let mut chosen = ChosenStride::usual(kind.strides());

        chosen.typed(text, view.printer());

        let mut stride = ShownStride::of(view, chosen.stride().clone());

        if let Some(problem) = chosen.problem() {
            stride.back.button.hold_back(problem);
            stride.forth.button.hold_back(problem);
        }

        Self {
            ready: chosen.ready().and_then(|ready| u32::try_from(ready).ok()),
            problem: chosen.problem().map(ToOwned::to_owned),
            stride,
        }
    }
}
