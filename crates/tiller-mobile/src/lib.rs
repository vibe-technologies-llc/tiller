mod action;
mod connection;
mod credential;
mod error;
mod listener;
mod number;
mod offer;
mod shown;

pub use self::{
    action::{PrinterAction, PrinterArgument, PrinterAxis, PrinterColor, PrinterControl},
    connection::PrinterConnection,
    credential::PrinterCredential,
    error::MobileError,
    listener::{PrinterArea, PrinterListener},
    number::{ShownScale, TypedNumber, read_number, show_number, step_number, written_number},
    offer::{Pressed, ShownButton, ShownOffer, ShownQuestion},
    shown::{
        ShownAxis, ShownBanner, ShownChannel, ShownConsole, ShownDial, ShownFan,
        ShownFilamentSensor, ShownHeater, ShownKind, ShownLight, ShownLine, ShownMacro,
        ShownMovement, ShownNotice, ShownOutputs, ShownPage, ShownParameter, ShownPart, ShownPin,
        ShownPrint, ShownSensor, ShownStanding, ShownStep, ShownTemperatures, ShownTone, pages,
    },
};

uniffi::setup_scaffolding!();
