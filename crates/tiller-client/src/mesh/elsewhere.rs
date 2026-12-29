use std::time::Duration;

use serde_json::{Map, Value};
use tiller_protocol::{
    calls::server::{GcodeOrigin, StoredGcode},
    objects::{BED_MESH, BedMeshSettings, CONFIGFILE, Place},
};

use super::{
    Probe,
    contact::{Contact, is_the_same_place, moved},
};
use crate::Printer;

const LONGEST_BETWEEN_POINTS: Duration = Duration::from_mins(1);
const LONGEST_SCAN: Duration = Duration::from_mins(10);
const LONGEST_UNTIL_THE_MESH: Duration = Duration::from_secs(2);
const FEWEST_ON_THE_PATH: usize = 2;
const FEWEST_IN_A_ROW: usize = 3;
const MOST_UNSURE: usize = 200;

const SAID: &str = "// ";
const SAID_IN_ERROR: &str = "!!";
const SCANS: &str = "// Beginning rapid surface scan";
const TRIES_AGAIN: &str = "retrying";
const PROBES_ANOTHER_AREA: [&str; 3] = [
    "// Adapted probe count: ",
    "// Generating new points",
    "// TILLER_MESH: probing around the part",
];
const TILLER_MESH_BEGINS: &str = "// TILLER_MESH: probing ";
const IS_COMPLETE: [&str; 2] = [
    "// Mesh Bed Leveling Complete",
    "// Mesh calibration complete",
];
const KLIPPER_CHANGED: &str = "// Klipper state: ";

const PROBE_LISTED_POINTS: [&str; 4] = ["z_tilt", "z_tilt_ng", "quad_gantry_level", "bed_tilt"];
const PROBES_SCREWS: &str = "screws_tilt_adjust";

#[derive(Clone, Debug, Default)]
pub struct Elsewhere {
    run: Run,
    heard_at: Duration,
}

#[derive(Clone, Debug)]
enum Run {
    Unsure {
        places: Vec<Contact>,
        is_heard_from_its_beginning: bool,
    },
    Announced,
    Counting {
        points: usize,
        last: Contact,
        path: Option<Vec<Place>>,
    },
    Scanning,
    Complete(Sight),
}

struct Recognised {
    path: Option<Vec<Place>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sight {
    Points {
        found: usize,
        expected: Option<usize>,
    },
    Scan,
}

impl Default for Run {
    fn default() -> Self {
        Self::begun(false)
    }
}

impl Run {
    fn begun(is_heard_from_its_beginning: bool) -> Self {
        Self::Unsure {
            places: Vec::new(),
            is_heard_from_its_beginning,
        }
    }
}

impl Elsewhere {
    pub fn read(now: Duration, stored: &[StoredGcode], printer: &Printer) -> Self {
        let mut elsewhere = Self::default();
        let responses = stored
            .iter()
            .filter(|stored| stored.origin == GcodeOrigin::Response);

        for StoredGcode { message, time, .. } in responses {
            let at = Duration::try_from_secs_f64(*time).unwrap_or_default();

            elsewhere.heard(at.min(now), message, printer);
        }

        elsewhere.falls_quiet(now);
        elsewhere
    }

    pub fn sight(&self) -> Option<Sight> {
        match &self.run {
            Run::Unsure { .. } | Run::Announced => None,
            Run::Scanning => Some(Sight::Scan),
            Run::Complete(sight) => Some(*sight),

            Run::Counting { points, path, .. } => Some(Sight::Points {
                found: *points,
                expected: path.as_ref().map(Vec::len),
            }),
        }
    }

    pub fn forget(&mut self) -> bool {
        self.turns_into(Run::default())
    }

    pub fn has_ended(&mut self) {
        if self.has_something_to_forget() {
            self.gives_up();
        }
    }

    pub fn quiet_at(&self) -> Option<Duration> {
        self.sight().map(|_| self.heard_at + self.patience())
    }

    pub fn falls_quiet(&mut self, now: Duration) -> bool {
        now >= self.heard_at + self.patience() && self.has_something_to_forget() && self.gives_up()
    }

    pub fn heard(&mut self, at: Duration, line: &str, printer: &Printer) -> bool {
        let was_given_up = self.falls_quiet(at);

        let is_news = if let Some(contact) = Contact::told_in(line) {
            self.heard_at = at;
            self.touched(contact, printer)
        } else {
            self.told(at, line, printer)
        };

        was_given_up || is_news
    }

    fn told(&mut self, at: Duration, line: &str, printer: &Printer) -> bool {
        let begins_with_one_of =
            |beginnings: &[&str]| beginnings.iter().any(|begins| line.starts_with(begins));

        if line.starts_with(SAID_IN_ERROR) || line.starts_with(KLIPPER_CHANGED) {
            return self.turns_into(Run::begun(true));
        }

        if begins_with_one_of(&IS_COMPLETE) {
            self.heard_at = at;
            return self.turns_into(self.sight().map_or_else(|| Run::begun(true), Run::Complete));
        }

        if !line.starts_with(SAID) || line.to_lowercase().contains(TRIES_AGAIN) {
            return false;
        }

        if begins_a_scan(line)
            || (line.starts_with(TILLER_MESH_BEGINS) && Probe::of(printer).scans_by_default())
        {
            self.heard_at = at;
            return self.turns_into(Run::Scanning);
        }

        match self.run {
            Run::Counting { .. } | Run::Scanning => false,

            _ if begins_with_one_of(&PROBES_ANOTHER_AREA) => {
                self.heard_at = at;
                self.turns_into(Run::Announced)
            }

            Run::Announced | Run::Complete(_) => false,
            Run::Unsure { .. } => self.turns_into(Run::begun(true)),
        }
    }

    fn touched(&mut self, contact: Contact, printer: &Printer) -> bool {
        match &mut self.run {
            Run::Scanning => false,

            Run::Complete(_) => {
                self.gives_up();
                self.touched(contact, printer);
                true
            }

            Run::Announced => self.turns_into(Run::Counting {
                points: 1,
                last: contact,
                path: None,
            }),

            Run::Counting { points, last, path } => {
                if is_the_same_place(last.as_told(), contact.as_told()) {
                    return false;
                }

                let is_on_the_path = path.as_ref().is_some_and(|path| {
                    let place = contact.on_the_bed(probe_offset(printer));

                    path.get(*points)
                        .is_some_and(|next| is_the_same_place(*next, place))
                });

                if !is_on_the_path {
                    *path = None;
                }

                *points += 1;
                *last = contact;
                true
            }

            Run::Unsure {
                places,
                is_heard_from_its_beginning,
            } => {
                let is_known = places
                    .last()
                    .is_some_and(|last| is_the_same_place(last.as_told(), contact.as_told()));

                if is_known {
                    return false;
                }

                if places.len() == MOST_UNSURE {
                    return self.forget();
                }

                places.push(contact);

                let Some(Recognised { path }) =
                    recognised(places, *is_heard_from_its_beginning, printer)
                else {
                    return false;
                };
                let points = places.len();

                self.turns_into(Run::Counting {
                    points,
                    last: contact,
                    path,
                })
            }
        }
    }

    fn turns_into(&mut self, run: Run) -> bool {
        let before = self.sight();

        self.run = run;
        before != self.sight()
    }

    fn gives_up(&mut self) -> bool {
        let is_known_to_be_over = matches!(self.run, Run::Complete(_));

        self.turns_into(Run::begun(is_known_to_be_over))
    }

    fn has_something_to_forget(&self) -> bool {
        !matches!(&self.run, Run::Unsure { places, .. } if places.is_empty())
    }

    fn patience(&self) -> Duration {
        match self.run {
            Run::Scanning => LONGEST_SCAN,
            Run::Complete(_) => LONGEST_UNTIL_THE_MESH,
            _ => LONGEST_BETWEEN_POINTS,
        }
    }
}

pub fn begins_a_scan(line: &str) -> bool {
    line.starts_with(SCANS)
}

fn recognised(
    contacts: &[Contact],
    is_heard_from_its_beginning: bool,
    printer: &Printer,
) -> Option<Recognised> {
    if contacts.len() < FEWEST_ON_THE_PATH {
        return None;
    }

    let offset = probe_offset(printer);
    let places: Vec<_> = contacts
        .iter()
        .map(|contact| contact.on_the_bed(offset))
        .collect();

    if somebody_elses_points(printer).iter().any(|points| {
        begins_with(points, &places) || begins_with(&all_moved(points, offset), &places)
    }) {
        return None;
    }

    let path = printer
        .status()
        .setting::<BedMeshSettings>(BED_MESH)
        .map(|settings| settings.path())
        .filter(|path| begins_with(path, &places));

    (path.is_some() || is_heard_from_its_beginning && go_there_and_back(&places))
        .then_some(Recognised { path })
}

fn begins_with(path: &[Place], places: &[Place]) -> bool {
    path.get(..places.len()).is_some_and(|path| {
        path.iter()
            .zip(places)
            .all(|(one, other)| is_the_same_place(*one, *other))
    })
}

fn all_moved(places: &[Place], by: Place) -> Vec<Place> {
    places.iter().map(|place| moved(*place, by)).collect()
}

fn go_there_and_back(places: &[Place]) -> bool {
    let [first, second, ..] = places else {
        return false;
    };

    let step = second[0] - first[0];

    let row = places
        .windows(2)
        .take_while(|pair| is_the_same_place(pair[1], moved(pair[0], [step, 0.0])))
        .count()
        + 1;

    let [turn, up, back, ..] = &places[row - 1..] else {
        return false;
    };

    step > 0.0
        && row >= FEWEST_IN_A_ROW
        && up[1] > turn[1]
        && is_the_same_place(*up, [turn[0], up[1]])
        && is_the_same_place(*back, moved(*up, [-step, 0.0]))
}

fn sections(printer: &Printer) -> Option<&Map<String, Value>> {
    printer.raw(CONFIGFILE)?.get("settings")?.as_object()
}

fn probe_offset(printer: &Printer) -> Place {
    sections(printer)
        .into_iter()
        .flat_map(Map::values)
        .find_map(|section| {
            Some([
                section.get("x_offset")?.as_f64()?,
                section.get("y_offset")?.as_f64()?,
            ])
        })
        .unwrap_or_default()
}

fn somebody_elses_points(printer: &Printer) -> Vec<Vec<Place>> {
    let Some(sections) = sections(printer) else {
        return Vec::new();
    };

    let listed = PROBE_LISTED_POINTS
        .into_iter()
        .filter_map(|name| serde_json::from_value(sections.get(name)?.get("points")?.clone()).ok());
    let screws = sections.get(PROBES_SCREWS).map(|section| {
        (1..)
            .map_while(|number| {
                let screw = section.get(format!("screw{number}"))?;

                serde_json::from_value(screw.clone()).ok()
            })
            .collect()
    });

    listed.chain(screws).collect()
}
