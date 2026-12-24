use tiller_protocol::objects::{BED_MESH, BedMeshSettings};

use super::{MeshDeed, ProbeWay, real};
use crate::{Action, CallId, Session};

const FOUND: [&str; 2] = ["// probe: at ", "// probe at "];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Measurement {
    call: CallId,
    points: usize,
    last_place: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Measuring {
    pub words: String,
    pub share: f64,
}

impl Measurement {
    pub fn asked_for(call: CallId) -> Self {
        Self {
            call,
            points: 0,
            last_place: String::new(),
        }
    }

    pub fn ends_with(&self, call: CallId) -> bool {
        self.call == call
    }

    pub fn heard(&mut self, line: &str) -> bool {
        let place = FOUND
            .iter()
            .find_map(|beginning| line.strip_prefix(beginning))
            .and_then(|rest| rest.split_whitespace().next());

        match place {
            Some(place) if place != self.last_place => {
                place.clone_into(&mut self.last_place);
                self.points += 1;
                true
            }

            _ => false,
        }
    }
}

impl Measuring {
    pub const TITLE: &str = "Measure";
    pub const NAME: &str = "Measuring the bed";

    pub fn refusal(session: &Session) -> Option<String> {
        let measure = Action::Mesh(MeshDeed::Measure {
            profile: MeshDeed::USUAL_PROFILE.to_owned(),
            way: ProbeWay::Usual,
        });

        session.offer(&measure).reason().map(ToString::to_string)
    }

    pub fn of(session: &Session) -> Option<Self> {
        let measurement = session.measurement()?;
        let settings: BedMeshSettings = session
            .printer()
            .status()
            .setting(BED_MESH)
            .unwrap_or_default();

        let (found, expected) = (measurement.points, settings.point_count());

        Some(match found {
            0 => Self {
                words: "Getting to the first point".to_owned(),
                share: 0.0,
            },

            found if found > expected => Self {
                words: format!("{found} points"),
                share: 1.0,
            },

            found => Self {
                words: format!("{found} of {expected} points"),
                share: real(found) / real(expected),
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_probed_several_times_is_counted_once() {
        let mut measurement = Measurement::asked_for(CallId(7));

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
