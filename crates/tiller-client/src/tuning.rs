use crate::{Action, Dial, Session};

const PERCENT: f64 = 100.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tuning {
    Speed,
    Flow,
}

impl Tuning {
    pub const ALL: [Self; 2] = [Self::Speed, Self::Flow];

    pub fn label(self) -> &'static str {
        match self {
            Self::Speed => "Speed",
            Self::Flow => "Flow",
        }
    }

    pub fn dial(self, session: &Session) -> Dial {
        let printer = session.known().printer;

        match self {
            Self::Speed => printer.speed_dial(),
            Self::Flow => printer.flow_dial(),
        }
    }

    pub fn set_to(self, percent: f64) -> Action {
        let factor = percent / PERCENT;

        match self {
            Self::Speed => Action::SetSpeed(factor),
            Self::Flow => Action::SetFlow(factor),
        }
    }
}
