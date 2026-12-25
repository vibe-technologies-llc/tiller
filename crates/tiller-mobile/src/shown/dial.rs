use tiller_client::{Step, Strides};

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

impl ShownStrides {
    pub(super) fn of(view: &View, strides: Strides) -> Self {
        Self {
            label: strides.label.to_owned(),
            all: strides
                .all
                .into_iter()
                .map(|stride| ShownStride {
                    shown: stride.shown,
                    back: ShownStep::of(view, stride.back),
                    forth: ShownStep::of(view, stride.forth),
                })
                .collect(),
            usual: u32::try_from(strides.usual).unwrap_or_default(),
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
