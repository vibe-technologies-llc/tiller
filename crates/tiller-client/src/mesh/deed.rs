use tiller_protocol::objects::{BED_MESH, BedMeshSettings, HEATER_BED};

use super::MeshMisfit;
use crate::{Axis, Printer, Question, Reason, action::script::Script};

const CALIBRATE: &str = "BED_MESH_CALIBRATE";
const PROFILE: &str = "BED_MESH_PROFILE";
const HOME: &str = "G28";
const MARKS_IN_A_NAME: [char; 6] = [' ', '.', '_', '-', '(', ')'];
const PROBES_OF_OTHER_NAMES: [&str; 6] = [
    "bltouch",
    "smart_effector",
    "beacon",
    "cartographer",
    "scanner",
    "bdsensor",
];
const EDDY_PROBE: &str = "probe_eddy_current";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MeshDeed {
    Measure { profile: String, way: ProbeWay },
    Load { profile: String },
    SaveAs { profile: String },
    Remove { profile: String },
    Clear,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProbeWay {
    #[default]
    Usual,
    Scan,
    FastScan,
}

impl ProbeWay {
    pub const LABEL: &str = "How";

    pub fn all_of(printer: &Printer) -> Vec<Self> {
        if sections(printer).any(|section| section == EDDY_PROBE) {
            vec![Self::Usual, Self::Scan, Self::FastScan]
        } else {
            vec![Self::Usual]
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Usual => "Probe",
            Self::Scan => "Scan",
            Self::FastScan => "Fast scan",
        }
    }

    fn method(self) -> Option<&'static str> {
        match self {
            Self::Usual => None,
            Self::Scan => Some("scan"),
            Self::FastScan => Some("rapid_scan"),
        }
    }
}

impl MeshDeed {
    pub const USUAL_PROFILE: &str = "default";
    pub const KEEP_AS: &str = "Keep it as";
    pub const SAVE_AS: &str = "Save the loaded mesh as";

    pub fn label(&self) -> &'static str {
        match self {
            Self::Measure { .. } => "Measure the bed",
            Self::Load { .. } => "Load",
            Self::SaveAs { .. } => "Save",
            Self::Remove { .. } => "Remove",
            Self::Clear => "Unload",
        }
    }

    pub fn problem_with_the_name(&self) -> Option<String> {
        let (Self::Measure { profile, .. } | Self::SaveAs { profile }) = self else {
            return None;
        };

        if profile.trim().is_empty() {
            return None;
        }

        let is_reserved =
            matches!(self, Self::SaveAs { .. }) && profile.trim() == Self::USUAL_PROFILE;

        fit_name(profile)
            .err()
            .or_else(|| is_reserved.then(|| MeshMisfit::ReservedName.into()))
            .map(|reason| reason.to_string())
    }

    pub(crate) fn measures(&self) -> bool {
        matches!(self, Self::Measure { .. })
    }

    pub(crate) fn reason_during_a_print(&self, is_paused: bool) -> Option<Reason> {
        match self {
            Self::SaveAs { .. } => None,
            Self::Measure { .. } if is_paused => Some(Reason::PrintInTheWay),
            _ => Some(Reason::Printing),
        }
    }

    pub(crate) fn script(&self, printer: &Printer) -> Result<String, Reason> {
        let mesh = printer.bed_mesh();

        match self {
            Self::Measure { profile, way } => {
                let script = Script::command(CALIBRATE).name("PROFILE", &fit_name(profile)?)?;
                let script = match way.method() {
                    Some(method) => script.name("METHOD", method)?,
                    None => script,
                };
                let script = script.finish();

                Ok(if is_homed(printer) {
                    script
                } else {
                    format!("{HOME}\n{script}")
                })
            }

            Self::Load { profile } => {
                is_known(printer, profile)?;

                if mesh.is_loaded() && mesh.profile_name == *profile {
                    return Err(MeshMisfit::AlreadyLoaded.into());
                }

                Ok(Script::command(PROFILE).name("LOAD", profile)?.finish())
            }

            Self::SaveAs { profile } => {
                if !mesh.is_loaded() {
                    return Err(MeshMisfit::NoneLoaded.into());
                }

                let name = fit_name(profile)?;

                if name == Self::USUAL_PROFILE {
                    return Err(MeshMisfit::ReservedName.into());
                }

                Ok(Script::command(PROFILE).name("SAVE", &name)?.finish())
            }

            Self::Remove { profile } => {
                is_known(printer, profile)?;

                Ok(Script::command(PROFILE).name("REMOVE", profile)?.finish())
            }

            Self::Clear if mesh.is_loaded() => Ok("BED_MESH_CLEAR".to_owned()),
            Self::Clear => Err(MeshMisfit::NoneLoaded.into()),
        }
    }

    pub(crate) fn question(&self, printer: &Printer) -> Option<Question> {
        let is_there = |profile: &str| printer.bed_mesh().profiles.contains_key(profile.trim());

        let (title, consequence, yes, no) = match self {
            Self::Measure { profile, .. } => {
                let replaces = is_there(profile)
                    .then(|| format!("The profile {} is replaced.", profile.trim()));
                let parts = [how_it_goes(printer), warmth(printer)]
                    .into_iter()
                    .chain(replaces)
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>();

                (
                    "Measure the bed?".to_owned(),
                    parts.join(" "),
                    "Measure",
                    "Back",
                )
            }

            Self::Remove { profile } => (
                format!("Remove the profile {profile}?"),
                "Its mesh is gone at once, and for good when the configuration is saved."
                    .to_owned(),
                "Remove",
                "Keep it",
            ),

            Self::SaveAs { profile } if is_there(profile) => (
                format!("Replace the profile {}?", profile.trim()),
                "It holds another mesh, which the loaded one takes the place of.".to_owned(),
                "Replace",
                "Back",
            ),

            Self::Load { .. } | Self::SaveAs { .. } | Self::Clear => return None,
        };

        Some(Question {
            title,
            consequence,
            yes: yes.to_owned(),
            no: no.to_owned(),
            is_provisional: false,
        })
    }
}

fn is_homed(printer: &Printer) -> bool {
    Axis::ALL.into_iter().all(|axis| axis.is_homed(printer))
}

fn is_known(printer: &Printer, profile: &str) -> Result<(), Reason> {
    if printer.bed_mesh().profiles.contains_key(profile) {
        Ok(())
    } else {
        Err(Reason::NotFound(format!("mesh profile {profile}")))
    }
}

fn fit_name(name: &str) -> Result<String, Reason> {
    let name = name.trim();
    let is_fit = name
        .chars()
        .all(|mark| mark.is_ascii_alphanumeric() || MARKS_IN_A_NAME.contains(&mark));

    if name.is_empty() {
        Err(Reason::UnfitName(String::new()))
    } else if is_fit {
        Ok(name.to_owned())
    } else {
        Err(MeshMisfit::UnfitName(name.to_owned()).into())
    }
}

fn sections(printer: &Printer) -> impl Iterator<Item = &str> {
    printer
        .raw("configfile")
        .and_then(|configfile| configfile.get("settings")?.as_object())
        .into_iter()
        .flat_map(|settings| settings.keys())
        .filter_map(|section| section.split_whitespace().next())
}

fn is_without_a_probe(printer: &Printer) -> bool {
    let is_a_probe =
        |section: &str| section.contains("probe") || PROBES_OF_OTHER_NAMES.contains(&section);
    let mut sections = sections(printer).peekable();

    sections.peek().is_some() && !sections.any(is_a_probe) && !printer.has("probe")
}

fn how_it_goes(printer: &Printer) -> String {
    let settings: BedMeshSettings = printer.status().setting(BED_MESH).unwrap_or_default();
    let points = settings.point_count();
    let homes = if is_homed(printer) {
        ""
    } else {
        "All axes are homed first. "
    };

    if is_without_a_probe(printer) {
        return format!(
            "{homes}This printer has no probe: at each of {points} points Klipper waits for TESTZ \
             and ACCEPT on the console. The bed has to be clear."
        );
    }

    format!(
        "{homes}The head goes to {points} points of the bed, which has to be clear, and the \
         nozzle clean."
    )
}

fn warmth(printer: &Printer) -> String {
    let set_to = |target: f64| printer.units().degrees.target(Some(target));
    let bed = printer.heater(HEATER_BED).map(|bed| {
        if bed.target > 0.0 {
            format!("The bed is set to {}.", set_to(bed.target))
        } else {
            "The bed is not heated. A warm bed has another shape, so heat it first as for a print."
                .to_owned()
        }
    });
    let nozzle = printer
        .active_extruder()
        .filter(|nozzle| nozzle.target > 0.0)
        .map(|nozzle| {
            format!(
                "The nozzle is set to {}, so filament may ooze onto the bed.",
                set_to(nozzle.target)
            )
        });

    bed.into_iter().chain(nozzle).collect::<Vec<_>>().join(" ")
}
