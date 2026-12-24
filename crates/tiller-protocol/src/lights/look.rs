use serde::{Deserialize, Serialize};

use super::{Rgbw, Stage};

#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Shows {
    #[default]
    Dark,
    Still,
    Bar,
    Breathe,
    Blink,
    Chase,
    Rainbow,
}

#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct Look {
    pub shows: Shows,
    pub color: Rgbw,
    pub background: Rgbw,
}

impl Look {
    pub const DARK: Self = Self {
        shows: Shows::Dark,
        color: Rgbw::DARK,
        background: Rgbw::DARK,
    };

    pub const fn in_one_colour(shows: Shows, color: Rgbw) -> Self {
        Self {
            shows,
            color,
            background: Rgbw::DARK,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct StageLooks {
    pub idle: Look,
    pub heating: Look,
    pub printing: Look,
    pub paused: Look,
    pub failed: Look,
    pub done: Look,
}

impl Default for StageLooks {
    fn default() -> Self {
        Self {
            idle: Look::DARK,
            heating: Look {
                shows: Shows::Bar,
                color: Rgbw::rgb(255, 80, 0),
                background: Rgbw::rgb(24, 4, 0),
            },
            printing: Look {
                shows: Shows::Bar,
                color: Rgbw::rgb(0, 120, 255),
                background: Rgbw::rgb(12, 12, 16),
            },
            paused: Look::in_one_colour(Shows::Breathe, Rgbw::rgb(255, 170, 0)),
            failed: Look::in_one_colour(Shows::Blink, Rgbw::rgb(255, 0, 0)),
            done: Look::in_one_colour(Shows::Still, Rgbw::rgb(0, 200, 40)),
        }
    }
}

impl StageLooks {
    pub fn of(&self, stage: Stage) -> Look {
        match stage {
            Stage::Idle => self.idle,
            Stage::Heating => self.heating,
            Stage::Printing => self.printing,
            Stage::Paused => self.paused,
            Stage::Failed => self.failed,
            Stage::Done => self.done,
        }
    }
}
