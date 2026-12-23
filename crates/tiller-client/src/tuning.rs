use crate::{Action, Dial, Session, Step, shared_reason};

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

    pub fn refusal(self, session: &Session) -> Option<String> {
        let as_it_is = self.set_to(self.dial(session).value);

        refusal_of(session, &as_it_is)
    }

    pub fn shared_refusal(session: &Session) -> Option<String> {
        let extruding = Step::extruding()
            .first()
            .and_then(|shortest| refusal_of(session, &shortest.action));
        let offsetting = refusal_of(session, &Action::SetZOffset(0.0));
        let [speed, flow] = Self::ALL.map(|tuning| tuning.refusal(session));

        shared_reason([extruding, offsetting, speed, flow])
    }

    pub fn set_to(self, percent: f64) -> Action {
        let factor = percent / PERCENT;

        match self {
            Self::Speed => Action::SetSpeed(factor),
            Self::Flow => Action::SetFlow(factor),
        }
    }
}

fn refusal_of(session: &Session, action: &Action) -> Option<String> {
    session.offer(action).reason().map(ToString::to_string)
}
