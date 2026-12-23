use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Check {
    Instructions,
    Parameters,
    Templates,
    Objects,
    Temperatures,
    ColdExtrusion,
    Homing,
    Reach,
    NozzleAndBed,
    NozzleAndPrint,
    Filament,
    FilamentCounting,
    HeatLeftOn,
    HotendFan,
    SpeedLimits,
    EndOfPrint,
    Protections,
    MotorCurrent,
    WhilePrinting,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NeedsLimits {
    No,
    ForSome,
    Yes,
}

impl Check {
    pub const ALL: [Self; 19] = [
        Self::Instructions,
        Self::Parameters,
        Self::Templates,
        Self::Objects,
        Self::Temperatures,
        Self::ColdExtrusion,
        Self::Homing,
        Self::Reach,
        Self::NozzleAndBed,
        Self::NozzleAndPrint,
        Self::Filament,
        Self::FilamentCounting,
        Self::HeatLeftOn,
        Self::HotendFan,
        Self::SpeedLimits,
        Self::EndOfPrint,
        Self::Protections,
        Self::MotorCurrent,
        Self::WhilePrinting,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::Instructions => "Unknown instructions",
            Self::Parameters => "Values and parameters",
            Self::Templates => "Templates of a macro",
            Self::Objects => "Objects that can be left out",
            Self::Temperatures => "Temperatures",
            Self::ColdExtrusion => "Pushing cold filament",
            Self::Homing => "Moving before homing",
            Self::Reach => "Moving too far",
            Self::NozzleAndBed => "Nozzle and bed",
            Self::NozzleAndPrint => "Nozzle and print",
            Self::Filament => "Too much filament",
            Self::FilamentCounting => "How filament is counted",
            Self::HeatLeftOn => "Heat left on",
            Self::HotendFan => "Fan of the hotend",
            Self::SpeedLimits => "Speed and acceleration",
            Self::EndOfPrint => "What ends a print",
            Self::Protections => "Protections switched off",
            Self::MotorCurrent => "Current of the motors",
            Self::WhilePrinting => "What does not belong in a print",
        }
    }

    pub fn summary(self) -> &'static str {
        match self {
            Self::Instructions => {
                "Instructions this printer does not know, those of other printers among them"
            }

            Self::Parameters => {
                "Values that cannot be read, and parameters that are missing or misspelt"
            }

            Self::Templates => "Braces and blocks in a macro that are opened and never closed",

            Self::Objects => {
                "Objects that begin without ending, so that leaving one out would leave out others"
            }

            Self::Temperatures => "Heaters set hotter or colder than they are built for",
            Self::ColdExtrusion => "Filament pushed through a nozzle that is not hot",
            Self::Homing => "Moves before the printer knows where the head is",
            Self::Reach => "Moves past the ends of the axes",
            Self::NozzleAndBed => "A nozzle that goes below the bed, or scrapes over it",

            Self::NozzleAndPrint => {
                "A nozzle that runs into what is printed already, on its way or while homing"
            }

            Self::Filament => "More filament at once than the printer allows",

            Self::FilamentCounting => {
                "Amounts of filament written one way and read the other, which pushes far too much or nearly nothing"
            }

            Self::HeatLeftOn => {
                "Heaters still on at the end, or a hot nozzle that stands still for long"
            }

            Self::HotendFan => "The fan that cools the hotend switched off while it is hot",
            Self::SpeedLimits => "Moves faster than the printer's configuration allows",
            Self::EndOfPrint => "Instructions that restart or stop the printer in the middle",
            Self::Protections => "Instructions that move motors without any check",
            Self::MotorCurrent => "More current for a motor than its configuration gives it",

            Self::WhilePrinting => {
                "Calibrations, and motors switched off, while something is being printed"
            }
        }
    }

    pub fn needs_limits(self) -> NeedsLimits {
        match self {
            Self::Reach | Self::Filament | Self::SpeedLimits | Self::MotorCurrent => {
                NeedsLimits::Yes
            }

            Self::Instructions
            | Self::Temperatures
            | Self::ColdExtrusion
            | Self::NozzleAndPrint
            | Self::HeatLeftOn => NeedsLimits::ForSome,

            _ => NeedsLimits::No,
        }
    }
}
