use std::fmt;

use super::Axis;
use crate::{
    CameraReason, CartographerReason, Channel, EditorReason, LightsReason, MeshMisfit, QueueReason,
    ReceiverReason, SettingsReason, SetupReason, SpoolReason, TimelapseReason, UpdateReason,
    UserReason, Warmth, format,
};

#[derive(Clone, Debug, PartialEq)]
pub enum Offer {
    Ready,
    Ask(Question),
    Refused(Reason),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    pub title: String,
    pub consequence: String,
    pub yes: String,
    pub no: String,
    pub is_provisional: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Reason {
    NotConnected,
    RefusedByServer,
    StillReading,
    KlipperNotRunning,
    KlipperStarting,
    KlipperShutDown,
    KlipperInError,
    Printing,
    PrintInTheWay,
    NothingPrinting,
    AlreadyPaused,
    NotPaused,
    AlreadyExcluded,
    NoOffsetToKeep,
    NowhereToKeepTheOffset,
    NoManualProbe,
    NoPowerWaits,
    InsideAContainer,
    NotHomed(Axis),
    NoExtruder,
    TooCold { coldest: Option<Warmth> },
    TooHot { highest: Warmth },
    TooLow { lowest: Warmth },
    TooFar { axis: Axis, from: f64, to: f64 },
    TooLong { longest: f64 },
    NotSettable,
    NotInConfiguration(&'static str),
    NotFound(String),
    NotAFraction,
    NotOnOrOff,
    NotOnTheScale { highest: f64 },
    NoSuchLed { count: usize },
    LacksChannel(Channel),
    NotAboveZero,
    NotANumber,
    UnfitText(String),
    BeingPrinted(String),
    ReadOnly,
    NoSuchFile(String),
    NameTaken(String),
    SameName,
    UnfitName(String),
    AlreadyThere(String),
    IntoItself(String),
    FolderNotRead(String),
    NothingChosen,
    NotPrintable(String),
    NoQueue,
    CannotPack,
    Queue(QueueReason),
    Mesh(MeshMisfit),
    Cartographer(CartographerReason),
    Setup(SetupReason),
    Timelapse(TimelapseReason),
    Camera(CameraReason),
    Spool(SpoolReason),
    Lights(LightsReason),
    Receiver(ReceiverReason),
    Users(UserReason),
    Settings(SettingsReason),
    Update(UpdateReason),
    Editor(EditorReason),
}

impl Offer {
    pub fn is_offered(&self) -> bool {
        !matches!(self, Self::Refused(_))
    }

    pub fn question(&self) -> Option<&Question> {
        match self {
            Self::Ask(question) => Some(question),
            Self::Ready | Self::Refused(_) => None,
        }
    }

    pub fn reason(&self) -> Option<&Reason> {
        match self {
            Self::Refused(reason) => Some(reason),
            Self::Ready | Self::Ask(_) => None,
        }
    }
}

impl fmt::Display for Reason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let words = match self {
            Self::NotConnected => "Not connected to the printer",
            Self::RefusedByServer => "The server refuses to answer",
            Self::StillReading => "Still reading the printer",
            Self::KlipperNotRunning => "Klipper is not running",
            Self::KlipperStarting => "Klipper is starting",
            Self::KlipperShutDown => "Klipper has shut down. Restart it first",
            Self::KlipperInError => "Klipper reports an error. Restart it once that is fixed",
            Self::Printing => "Not during a print",
            Self::PrintInTheWay => "The nozzle would run into the paused print",
            Self::NothingPrinting => "Nothing is being printed",
            Self::AlreadyPaused => "The print is already paused",
            Self::NotPaused => "The print is not paused",
            Self::AlreadyExcluded => "Already left out",
            Self::NoOffsetToKeep => "There is no offset to keep",
            Self::NowhereToKeepTheOffset => "Klipper cannot keep the offset of this printer",
            Self::NoManualProbe => "No manual Z probe is running",
            Self::NoPowerWaits => "Nothing waits for the end of the print",

            Self::InsideAContainer => {
                "The server runs in a container and does not reach the computer around it"
            }

            Self::NoExtruder => "The printer has no extruder",
            Self::NotSettable => "Klipper controls this by itself",
            Self::NotAFraction => "Between 0 and 100 %",
            Self::NotOnOrOff => "Only on or off",
            Self::NotAboveZero => "Must be more than zero",
            Self::NotANumber => "Not a number",

            Self::NoSuchLed { count: 1 } => "This light has only one LED",

            Self::NoSuchLed { count } => {
                return write!(formatter, "This light has {count} LEDs");
            }

            Self::NotOnTheScale { highest } => {
                return write!(formatter, "Between 0 and {highest}");
            }

            Self::LacksChannel(channel) => {
                return write!(formatter, "This light has no {channel}");
            }

            Self::NotHomed(axis) => return write!(formatter, "Home {axis} first"),

            Self::TooCold { coldest } => return too_cold(*coldest, formatter),

            Self::TooHot { highest } => {
                return write!(formatter, "At most {highest}");
            }

            Self::TooLow { lowest } => {
                return write!(formatter, "At least {lowest}, or off");
            }

            Self::TooFar { axis, from, to } => {
                return write!(
                    formatter,
                    "{axis} goes from {} to {}",
                    format::position(*from),
                    format::length(*to)
                );
            }

            Self::TooLong { longest } => {
                return write!(formatter, "At most {} at once", format::length(*longest));
            }

            Self::NotInConfiguration(section) => {
                return write!(formatter, "Klipper's configuration has no [{section}]");
            }

            Self::NotFound(name) => return write!(formatter, "The printer has no {name}"),

            Self::ReadOnly => "The server lets nobody change this folder",
            Self::SameName => "That is its name already",
            Self::NothingChosen => "Nothing is chosen",
            Self::NoQueue => "This server keeps no queue",
            Self::CannotPack => "This server does not pack files into an archive",
            Self::UnfitName(name) if name.is_empty() => "It needs a name",

            Self::BeingPrinted(name) => return write!(formatter, "{name} is being printed"),
            Self::Queue(reason) => return reason.fmt(formatter),
            Self::Mesh(misfit) => return misfit.fmt(formatter),
            Self::Cartographer(reason) => return reason.fmt(formatter),
            Self::Setup(reason) => return reason.fmt(formatter),
            Self::Timelapse(reason) => return reason.fmt(formatter),
            Self::Camera(reason) => return reason.fmt(formatter),
            Self::Users(reason) => return reason.fmt(formatter),
            Self::Spool(reason) => return reason.fmt(formatter),
            Self::Lights(reason) => return reason.fmt(formatter),
            Self::Receiver(reason) => return reason.fmt(formatter),
            Self::Settings(reason) => return reason.fmt(formatter),
            Self::Update(reason) => return reason.fmt(formatter),
            Self::Editor(reason) => return reason.fmt(formatter),
            Self::NoSuchFile(name) => return write!(formatter, "{name} is not there anymore"),
            Self::NameTaken(name) => return write!(formatter, "There is a {name} here already"),
            Self::UnfitName(name) => return write!(formatter, "{name:?} cannot be a name"),
            Self::AlreadyThere(name) => return write!(formatter, "{name} is there already"),

            Self::IntoItself(name) => {
                return write!(formatter, "{name} cannot go into itself");
            }

            Self::FolderNotRead(name) => {
                return write!(formatter, "What is in {name} is not known yet");
            }

            Self::NotPrintable(name) => {
                return write!(formatter, "{name} is no file Klipper prints");
            }

            Self::UnfitText(text) if text.is_empty() => "Nothing was given",

            Self::UnfitText(text) => {
                return write!(formatter, "{text:?} cannot be put into G-code");
            }
        };

        formatter.write_str(words)
    }
}

fn too_cold(coldest: Option<Warmth>, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    match coldest {
        None => formatter.write_str("The extruder is too cold"),

        Some(coldest) => write!(formatter, "The extruder is colder than {coldest}"),
    }
}
