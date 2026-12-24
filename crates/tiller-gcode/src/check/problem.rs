use std::mem;

use super::{checks::Check, finding::Severity, own_tests::OwnTest};

pub const A_LONG_TIME_IDLE: f64 = 2.0 * 3600.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
    Z,
}

impl Axis {
    pub const ALL: [Self; 3] = [Self::X, Self::Y, Self::Z];

    pub fn letter(self) -> &'static str {
        match self {
            Self::X => "X",
            Self::Y => "Y",
            Self::Z => "Z",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArcTrouble {
    AfterRelative,
    Radius,
    NoCentre,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TemplateTrouble {
    NeverClosed,
    BlockNeverEnds { block: String },
    EndsNothing { ending: String },
    NotUnderstood { reason: String },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HeatBound {
    Printer(f64),
    Reason(f64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfigProblem {
    OutsideSection,
    MissingSeparator,
    RepeatedSection,
    MissingInclude,
    ContinuedOption,
    DamagedAutosave,
    ChangedAutosave,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Problem {
    Configuration(ConfigProblem),
    UnknownInstruction {
        name: String,
        nearest: Option<String>,
    },
    MisnumberedInstruction {
        name: String,
        meant: String,
    },
    OtherPrintersInstruction {
        name: String,
        instead: String,
    },
    RefusedInstruction {
        name: String,
        instead: String,
    },
    MissingSection {
        name: String,
        section: String,
    },
    CommentWithHash,
    NotAnInstruction {
        written: String,
    },
    LastLineNotEnded,
    NotANumber {
        name: String,
        parameter: String,
        written: String,
    },
    NoValue {
        name: String,
        parameter: String,
    },
    NoEqualsSign {
        name: String,
        written: String,
    },
    OpenQuote {
        name: String,
    },
    MissingParameter {
        name: String,
        parameter: String,
    },
    UnknownParameter {
        name: String,
        parameter: String,
        nearest: Option<String>,
    },
    NoSpeed {
        written: String,
    },
    ArcRefused(ArcTrouble),
    BrokenTemplate(TemplateTrouble),
    ObjectNotEnded {
        object: String,
    },
    ObjectNotBegun {
        object: Option<String>,
    },
    AnotherObjectEnded {
        open: String,
        ended: String,
    },
    TooHot {
        heater: String,
        asked: f64,
        highest: HeatBound,
    },
    TooCold {
        heater: String,
        asked: f64,
        lowest: f64,
    },
    NoSuchHeater {
        heater: String,
        nearest: Option<String>,
    },
    PushesColdFilament {
        extruder: String,
        asked: Option<f64>,
        needed: Option<f64>,
    },
    PushesWithoutWaiting {
        extruder: String,
        asked: f64,
    },
    PrintsWhileCooling {
        extruder: String,
    },
    MovesUnhomed {
        axis: Axis,
    },
    LeavesTheAxis {
        axis: Axis,
        to: f64,
        end: f64,
    },
    LeavesTheCircle {
        distance: f64,
        radius: f64,
    },
    IntoTheBed {
        height: f64,
    },
    ScrapesTheBed {
        height: f64,
    },
    ThroughThePrint {
        height: f64,
        printed: f64,
    },
    LowersOntoThePrint {
        name: String,
        printed: f64,
    },
    TooMuchAtOnce {
        length: f64,
        longest: f64,
    },
    LineTooThick {
        area: f64,
        largest: f64,
    },
    TotalsTakenForSteps,
    StepsTakenForTotals,
    HotAndStill {
        seconds: f64,
    },
    LeftOn {
        heater: String,
        asked: f64,
        idle_timeout: Option<f64>,
    },
    HotendFanOff {
        fan: String,
    },
    TooFast {
        asked: f64,
        fastest: f64,
    },
    RaisesTheSpeed {
        asked: f64,
        configured: f64,
    },
    TooQuick {
        asked: f64,
        quickest: f64,
    },
    EndsThePrint {
        name: String,
    },
    MovesUnchecked {
        name: String,
    },
    TooMuchCurrent {
        stepper: String,
        asked: f64,
        configured: f64,
    },
    MotorOffWhilePrinting {
        stepper: String,
    },
    CalibratesWhilePrinting {
        name: String,
    },
    OwnTestFailed {
        test: OwnTest,
        found: Option<f64>,
    },
}

impl Problem {
    pub fn check(&self) -> Option<Check> {
        Some(match self {
            Self::UnknownInstruction { .. }
            | Self::MisnumberedInstruction { .. }
            | Self::OtherPrintersInstruction { .. }
            | Self::RefusedInstruction { .. }
            | Self::MissingSection { .. }
            | Self::CommentWithHash
            | Self::NotAnInstruction { .. }
            | Self::LastLineNotEnded => Check::Instructions,

            Self::NotANumber { .. }
            | Self::NoValue { .. }
            | Self::NoEqualsSign { .. }
            | Self::OpenQuote { .. }
            | Self::MissingParameter { .. }
            | Self::UnknownParameter { .. }
            | Self::NoSpeed { .. }
            | Self::ArcRefused(_) => Check::Parameters,

            Self::BrokenTemplate(_) => Check::Templates,

            Self::ObjectNotEnded { .. }
            | Self::ObjectNotBegun { .. }
            | Self::AnotherObjectEnded { .. } => Check::Objects,

            Self::TooHot { .. } | Self::TooCold { .. } | Self::NoSuchHeater { .. } => {
                Check::Temperatures
            }

            Self::PushesColdFilament { .. }
            | Self::PushesWithoutWaiting { .. }
            | Self::PrintsWhileCooling { .. } => Check::ColdExtrusion,

            Self::MovesUnhomed { .. } => Check::Homing,
            Self::LeavesTheAxis { .. } | Self::LeavesTheCircle { .. } => Check::Reach,
            Self::IntoTheBed { .. } | Self::ScrapesTheBed { .. } => Check::NozzleAndBed,

            Self::ThroughThePrint { .. } | Self::LowersOntoThePrint { .. } => Check::NozzleAndPrint,

            Self::TooMuchAtOnce { .. } | Self::LineTooThick { .. } => Check::Filament,
            Self::TotalsTakenForSteps | Self::StepsTakenForTotals => Check::FilamentCounting,
            Self::HotAndStill { .. } | Self::LeftOn { .. } => Check::HeatLeftOn,
            Self::HotendFanOff { .. } => Check::HotendFan,

            Self::TooFast { .. } | Self::RaisesTheSpeed { .. } | Self::TooQuick { .. } => {
                Check::SpeedLimits
            }

            Self::EndsThePrint { .. } => Check::EndOfPrint,
            Self::MovesUnchecked { .. } => Check::Protections,
            Self::TooMuchCurrent { .. } => Check::MotorCurrent,

            Self::MotorOffWhilePrinting { .. } | Self::CalibratesWhilePrinting { .. } => {
                Check::WhilePrinting
            }

            Self::Configuration(_) | Self::OwnTestFailed { .. } => return None,
        })
    }

    pub fn severity(&self) -> Severity {
        match self {
            Self::Configuration(
                ConfigProblem::OutsideSection
                | ConfigProblem::MissingSeparator
                | ConfigProblem::MissingInclude,
            )
            | Self::RefusedInstruction { .. }
            | Self::NotANumber { .. }
            | Self::NoValue { .. }
            | Self::NoEqualsSign { .. }
            | Self::OpenQuote { .. }
            | Self::MissingParameter { .. }
            | Self::NoSpeed { .. }
            | Self::ArcRefused(_)
            | Self::BrokenTemplate(_)
            | Self::TooHot {
                highest: HeatBound::Printer(_),
                ..
            }
            | Self::TooCold { .. }
            | Self::NoSuchHeater { .. }
            | Self::PushesColdFilament { .. }
            | Self::PushesWithoutWaiting { .. }
            | Self::PrintsWhileCooling { .. }
            | Self::MovesUnhomed { .. }
            | Self::LeavesTheAxis { .. }
            | Self::LeavesTheCircle { .. }
            | Self::TooMuchAtOnce { .. }
            | Self::LineTooThick { .. }
            | Self::TotalsTakenForSteps
            | Self::EndsThePrint { .. } => Severity::EndsThePrint,

            Self::MisnumberedInstruction { .. }
            | Self::TooHot { .. }
            | Self::IntoTheBed { .. }
            | Self::ScrapesTheBed { .. }
            | Self::ThroughThePrint { .. }
            | Self::LowersOntoThePrint { .. }
            | Self::StepsTakenForTotals
            | Self::HotendFanOff { .. }
            | Self::MovesUnchecked { .. }
            | Self::TooMuchCurrent { .. }
            | Self::MotorOffWhilePrinting { .. }
            | Self::CalibratesWhilePrinting { .. }
            | Self::OwnTestFailed { .. } => Severity::CanHarm,

            Self::LeftOn { idle_timeout, .. }
                if idle_timeout.is_some_and(|timeout| timeout > A_LONG_TIME_IDLE) =>
            {
                Severity::CanHarm
            }

            Self::MissingSection { section, .. } if section == "gcode_arcs" => Severity::CanHarm,

            Self::Configuration(_)
            | Self::UnknownInstruction { .. }
            | Self::OtherPrintersInstruction { .. }
            | Self::MissingSection { .. }
            | Self::CommentWithHash
            | Self::NotAnInstruction { .. }
            | Self::LastLineNotEnded
            | Self::UnknownParameter { .. }
            | Self::ObjectNotEnded { .. }
            | Self::ObjectNotBegun { .. }
            | Self::AnotherObjectEnded { .. }
            | Self::HotAndStill { .. }
            | Self::LeftOn { .. }
            | Self::TooFast { .. }
            | Self::RaisesTheSpeed { .. }
            | Self::TooQuick { .. } => Severity::WorthALook,
        }
    }

    pub fn is_same_as(&self, other: &Self) -> bool {
        mem::discriminant(self) == mem::discriminant(other)
            && match (self, other) {
                (Self::Configuration(one), Self::Configuration(other)) => one == other,
                (Self::ArcRefused(one), Self::ArcRefused(other)) => one == other,
                (Self::BrokenTemplate(one), Self::BrokenTemplate(other)) => one == other,

                (
                    Self::OwnTestFailed { test: one, .. },
                    Self::OwnTestFailed { test: other, .. },
                ) => one == other,

                (
                    Self::LeavesTheAxis { axis, to, end },
                    Self::LeavesTheAxis {
                        axis: other_axis,
                        to: other_to,
                        end: other_end,
                    },
                ) => axis == other_axis && (to < end) == (other_to < other_end),

                (Self::MovesUnhomed { axis: one }, Self::MovesUnhomed { axis: other }) => {
                    one == other
                }

                _ => self.subject() == other.subject(),
            }
    }

    fn subject(&self) -> (&str, &str) {
        match self {
            Self::NotANumber {
                name, parameter, ..
            }
            | Self::NoValue { name, parameter }
            | Self::MissingParameter { name, parameter }
            | Self::UnknownParameter {
                name, parameter, ..
            } => (name, parameter),

            Self::UnknownInstruction { name, .. }
            | Self::MisnumberedInstruction { name, .. }
            | Self::OtherPrintersInstruction { name, .. }
            | Self::RefusedInstruction { name, .. }
            | Self::MissingSection { name, .. }
            | Self::NoEqualsSign { name, .. }
            | Self::OpenQuote { name }
            | Self::LowersOntoThePrint { name, .. }
            | Self::EndsThePrint { name }
            | Self::MovesUnchecked { name }
            | Self::CalibratesWhilePrinting { name } => (name, ""),

            Self::ObjectNotEnded { object } => (object, ""),
            Self::AnotherObjectEnded { open, ended } => (open, ended),

            Self::TooHot { heater, .. }
            | Self::TooCold { heater, .. }
            | Self::NoSuchHeater { heater, .. }
            | Self::LeftOn { heater, .. } => (heater, ""),

            Self::PushesColdFilament { extruder, .. }
            | Self::PushesWithoutWaiting { extruder, .. }
            | Self::PrintsWhileCooling { extruder } => (extruder, ""),

            Self::HotendFanOff { fan } => (fan, ""),

            Self::TooMuchCurrent { stepper, .. } | Self::MotorOffWhilePrinting { stepper } => {
                (stepper, "")
            }

            _ => ("", ""),
        }
    }

    pub fn keep_the_worse(&mut self, other: Self) {
        let is_worse = match (&*self, &other) {
            (Self::TooHot { asked: one, .. }, Self::TooHot { asked: other, .. })
            | (Self::TooFast { asked: one, .. }, Self::TooFast { asked: other, .. })
            | (
                Self::RaisesTheSpeed { asked: one, .. },
                Self::RaisesTheSpeed { asked: other, .. },
            )
            | (Self::TooQuick { asked: one, .. }, Self::TooQuick { asked: other, .. })
            | (
                Self::TooMuchCurrent { asked: one, .. },
                Self::TooMuchCurrent { asked: other, .. },
            )
            | (
                Self::TooMuchAtOnce { length: one, .. },
                Self::TooMuchAtOnce { length: other, .. },
            )
            | (Self::LineTooThick { area: one, .. }, Self::LineTooThick { area: other, .. })
            | (
                Self::LeavesTheCircle { distance: one, .. },
                Self::LeavesTheCircle {
                    distance: other, ..
                },
            )
            | (
                Self::LowersOntoThePrint { printed: one, .. },
                Self::LowersOntoThePrint { printed: other, .. },
            )
            | (Self::HotAndStill { seconds: one }, Self::HotAndStill { seconds: other }) => {
                other > one
            }

            (Self::TooCold { asked: one, .. }, Self::TooCold { asked: other, .. })
            | (Self::IntoTheBed { height: one }, Self::IntoTheBed { height: other })
            | (Self::ScrapesTheBed { height: one }, Self::ScrapesTheBed { height: other }) => {
                other < one
            }

            (Self::LeavesTheAxis { to: one, end, .. }, Self::LeavesTheAxis { to: other, .. }) => {
                (other - end).abs() > (one - end).abs()
            }

            (
                Self::ThroughThePrint {
                    height: one,
                    printed: one_printed,
                },
                Self::ThroughThePrint { height, printed },
            ) => printed - height > one_printed - one,

            (
                Self::OwnTestFailed {
                    test: OwnTest::HeightAtLeast(_),
                    found: Some(one),
                },
                Self::OwnTestFailed {
                    found: Some(other), ..
                },
            ) => other < one,

            (
                Self::OwnTestFailed {
                    found: Some(one), ..
                },
                Self::OwnTestFailed {
                    found: Some(other), ..
                },
            ) => other > one,

            _ => false,
        };

        if is_worse {
            *self = other;
        }
    }
}
