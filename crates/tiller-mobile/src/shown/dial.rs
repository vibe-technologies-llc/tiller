use tiller_client::Step;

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
    pub button: ShownButton,
}

impl ShownStep {
    pub(super) fn all(view: &View, steps: Vec<Step>) -> Vec<Self> {
        steps
            .into_iter()
            .map(|step| Self {
                shown: step.shown,
                button: view.button(step.action),
            })
            .collect()
    }
}
