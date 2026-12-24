use tiller_protocol::{
    KlippyState,
    objects::{BED_MESH, CONFIGFILE},
};

use super::Measuring;
use crate::{Phase, Printer, Session};

const NO_SECTION: &str = "Klipper's configuration has no [bed_mesh]. With that section and a probe \
                          the bed is measured, and its shape evened out while printing.";
const NEIGHBOURS: [(&str, &str); 4] = [
    (
        "bed_tilt",
        "It has [bed_tilt], which evens out a slope and knows no other shape.",
    ),
    (
        "screws_tilt_adjust",
        "It has [screws_tilt_adjust]: SCREWS_TILT_CALCULATE on the console says how far to turn \
         each screw.",
    ),
    (
        "bed_screws",
        "It has [bed_screws]: BED_SCREWS_ADJUST on the console goes from screw to screw.",
    ),
    (
        "delta_calibrate",
        "It has [delta_calibrate]: DELTA_CALIBRATE on the console finds the shape of the printer.",
    ),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MeshBlank {
    pub title: &'static str,
    pub words: String,
    pub can_have_a_mesh: bool,
}

impl MeshBlank {
    pub fn of(session: &Session) -> Option<Self> {
        let printer = session.known().printer;
        let mesh = printer.bed_mesh();

        if mesh.is_loaded() {
            return None;
        }

        let blank = |title, words: &str, can_have_a_mesh| {
            Some(Self {
                title,
                words: words.to_owned(),
                can_have_a_mesh,
            })
        };

        if let Some(measuring) = Measuring::of(session) {
            return blank(Measuring::NAME, &format!("{}.", measuring.words), true);
        }

        let is_known = printer.has(CONFIGFILE)
            && (printer.klippy().state == KlippyState::Ready || printer.has(BED_MESH));

        if !is_known {
            return blank(
                "No mesh to show",
                if session.phase() == Phase::Live {
                    "It appears here once Klipper runs again."
                } else {
                    "It appears here once Klipper answers."
                },
                true,
            );
        }

        if !printer.has(BED_MESH) {
            return blank(
                "This printer keeps no bed mesh",
                &without_a_section(printer),
                false,
            );
        }

        blank(
            "No mesh is loaded",
            if mesh.profiles.is_empty() {
                "The nozzle keeps one height over the whole bed. Measure the bed, and its shape \
                 appears here."
            } else {
                "The nozzle keeps one height over the whole bed. Load a profile, or measure the \
                 bed, and its shape appears here."
            },
            true,
        )
    }
}

fn without_a_section(printer: &Printer) -> String {
    let has = |section: &str| {
        printer
            .raw(CONFIGFILE)
            .and_then(|configfile| configfile.get("settings")?.get(section))
            .is_some()
    };
    let neighbours = NEIGHBOURS
        .into_iter()
        .filter(|(section, _)| has(section))
        .map(|(_, words)| words);

    std::iter::once(NO_SECTION)
        .chain(neighbours)
        .collect::<Vec<_>>()
        .join(" ")
}
