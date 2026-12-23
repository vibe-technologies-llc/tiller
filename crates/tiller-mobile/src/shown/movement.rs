use tiller_client::{Action, Axis, Homing, Step, format};

use crate::{PrinterAxis, PrinterControl, ShownButton, ShownDial, ShownStep, connection::View};

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownMovement {
    pub is_old: bool,
    pub axes: Vec<ShownAxis>,
    pub home_all: ShownButton,
    pub extrude: Vec<ShownStep>,
    pub retract: Vec<ShownStep>,
    pub speed: ShownDial,
    pub flow: ShownDial,
    pub z_offset: String,
    pub z_offset_steps: Vec<ShownStep>,
    pub clear_z_offset: ShownButton,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownAxis {
    pub axis: PrinterAxis,
    pub name: String,
    pub position: String,
    pub is_homed: bool,
    pub home: ShownButton,
    pub steps: Vec<ShownStep>,
}

impl ShownMovement {
    pub(crate) fn of(view: &View) -> Self {
        let printer = view.printer();

        Self {
            is_old: view.is_old(),
            axes: Axis::ALL.map(|axis| ShownAxis::of(view, axis)).into(),
            home_all: view.button(Action::Home(Homing::All)),
            extrude: ShownStep::all(view, Step::extruding()),
            retract: ShownStep::all(view, Step::retracting()),
            speed: view.dial(PrinterControl::Speed, &printer.speed_dial()),
            flow: view.dial(PrinterControl::Flow, &printer.flow_dial()),
            z_offset: format::offset(printer.z_offset()),
            z_offset_steps: ShownStep::all(view, Step::of_the_z_offset()),
            clear_z_offset: view.button(Action::SetZOffset(0.0)),
        }
    }
}

impl ShownAxis {
    fn of(view: &View, axis: Axis) -> Self {
        let printer = view.printer();

        Self {
            axis: axis.into(),
            name: axis.to_string(),
            position: axis.position(printer),
            is_homed: axis.is_homed(printer),
            home: view.button(Action::Home(Homing::One(axis))),
            steps: ShownStep::all(view, Step::along(axis)),
        }
    }
}
