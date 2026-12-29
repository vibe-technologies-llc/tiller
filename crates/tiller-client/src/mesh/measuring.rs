use tiller_protocol::objects::{BED_MESH, BedMeshSettings};

use super::{
    MeshDeed, ProbeWay,
    contact::{Contact, is_the_same_place},
    elsewhere::{Sight, begins_a_scan},
    real,
};
use crate::{Action, CallId, Session, format::counted};

#[derive(Clone, Debug, PartialEq)]
pub struct Measurement {
    call: CallId,
    points: usize,
    last: Option<Contact>,
    is_a_scan: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Measuring {
    pub words: String,
    pub share: Option<f64>,
}

impl Measurement {
    pub fn asked_for(call: CallId, is_a_scan: bool) -> Self {
        Self {
            call,
            points: 0,
            last: None,
            is_a_scan,
        }
    }

    pub fn ends_with(&self, call: CallId) -> bool {
        self.call == call
    }

    pub fn heard(&mut self, line: &str) -> bool {
        let Some(contact) = Contact::told_in(line) else {
            return begins_a_scan(line) && !std::mem::replace(&mut self.is_a_scan, true);
        };

        if self
            .last
            .is_some_and(|last| is_the_same_place(last.as_told(), contact.as_told()))
        {
            return false;
        }

        self.last = Some(contact);
        self.points += 1;
        true
    }
}

impl Measuring {
    pub const TITLE: &str = "Measure";
    pub const NAME: &str = "Measuring the bed";

    const SCANNING: &str = "The probe goes over the whole area without a stop";

    pub fn refusal(session: &Session) -> Option<String> {
        let measure = Action::Mesh(MeshDeed::Measure {
            profile: MeshDeed::USUAL_PROFILE.to_owned(),
            way: ProbeWay::usual_of(session.printer()),
        });

        session.offer(&measure).reason().map(ToString::to_string)
    }

    pub fn of(session: &Session) -> Option<Self> {
        let Some(pressed) = session.measurement() else {
            return session.measurement_elsewhere().map(Self::seen);
        };

        if pressed.is_a_scan {
            return Some(Self::seen(Sight::Scan));
        }

        let settings: BedMeshSettings = session
            .printer()
            .status()
            .setting(BED_MESH)
            .unwrap_or_default();

        Some(Self::seen(Sight::Points {
            found: pressed.points,
            expected: Some(settings.point_count()),
        }))
    }

    fn seen(sight: Sight) -> Self {
        match sight {
            Sight::Scan => Self {
                words: Self::SCANNING.to_owned(),
                share: None,
            },

            Sight::Points { found: 0, .. } => Self {
                words: "Getting to the first point".to_owned(),
                share: Some(0.0),
            },

            Sight::Points {
                found,
                expected: Some(expected),
            } if found <= expected => Self {
                words: format!("{found} of {expected} points"),
                share: Some(real(found) / real(expected)),
            },

            Sight::Points { found, .. } => Self {
                words: counted(found, "point"),
                share: None,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_probed_several_times_is_counted_once() {
        let mut measurement = Measurement::asked_for(CallId(7), false);

        let told = [
            "// probe: at 15.000,15.000 bed will contact at z=0.101000",
            "// probe: at 15.000,15.000 bed will contact at z=0.102000",
            "// Homing",
            "// probe at 66.000,15.000 is z=0.100000",
        ]
        .map(|line| measurement.heard(line));

        assert_eq!(told, [true, false, false, true]);
        assert_eq!(measurement.points, 2);
        assert!(measurement.ends_with(CallId(7)));
    }
}
