use serde_json::Value;
use tiller_protocol::objects::{BED_MESH, BedMeshProfile, CONFIGFILE};

use super::{Grade, MeshDeed, flatness::millimetres};
use crate::{Action, Phase, Printer, Session};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeshProfiles {
    pub profiles: Vec<MeshProfile>,
    pub nothing_kept: Option<&'static str>,
    pub unsaved: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MeshProfile {
    pub name: String,
    pub is_loaded: bool,
    pub range: Option<(Grade, String)>,
    pub load: Action,
    pub remove: Action,
}

impl MeshProfiles {
    pub const TITLE: &str = "Profiles";
    const NONE: &str = "No profile is kept. Measuring the bed makes one.";
    pub const LOADED: &str = "Loaded";

    pub fn of(session: &Session) -> Self {
        let printer = session.known().printer;
        let mesh = printer.bed_mesh();

        Self {
            profiles: mesh
                .profiles
                .iter()
                .map(|(name, profile)| MeshProfile {
                    name: name.clone(),
                    is_loaded: mesh.is_loaded() && mesh.profile_name == *name,
                    range: range_of(profile),
                    load: Action::Mesh(MeshDeed::Load {
                        profile: name.clone(),
                    }),
                    remove: Action::Mesh(MeshDeed::Remove {
                        profile: name.clone(),
                    }),
                })
                .collect(),
            nothing_kept: (printer.has(BED_MESH) && mesh.profiles.is_empty()).then_some(Self::NONE),
            unsaved: (session.phase() == Phase::Live)
                .then(|| unsaved(printer))
                .flatten(),
        }
    }
}

fn range_of(profile: &BedMeshProfile) -> Option<(Grade, String)> {
    let heights = || profile.points.iter().flatten().copied();
    let lowest = heights().reduce(f64::min)?;
    let highest = heights().reduce(f64::max)?;

    let grade = Grade::of(highest - lowest);

    Some((
        grade,
        format!("{} · {}", millimetres(highest - lowest), grade.word()),
    ))
}

fn unsaved(printer: &Printer) -> Option<String> {
    let configfile = printer.raw(CONFIGFILE)?;
    let is_pending = configfile
        .get("save_config_pending")
        .and_then(Value::as_bool)
        .unwrap_or_default();

    if !is_pending {
        return None;
    }

    let Some(items) = configfile
        .get("save_config_pending_items")
        .and_then(Value::as_object)
    else {
        return Some("The configuration has changes that a restart forgets.".to_owned());
    };

    let profiles = |is_removed: bool| {
        items
            .iter()
            .filter(|(_, options)| options.is_null() == is_removed)
            .filter_map(|(section, _)| section.strip_prefix(BED_MESH)?.strip_prefix(' '))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let sentences = [
        ("A restart forgets", profiles(false)),
        ("A restart brings back", profiles(true)),
    ]
    .into_iter()
    .filter(|(_, names)| !names.is_empty())
    .map(|(what, names)| format!("{what} {names}."))
    .collect::<Vec<_>>();

    (!sentences.is_empty()).then(|| {
        format!(
            "{} Saving the configuration keeps it as it is here.",
            sentences.join(" ")
        )
    })
}
