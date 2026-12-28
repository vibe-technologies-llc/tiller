use tiller_protocol::calls::macros::{SectionStanding, SectionState};

use super::standing::{Sight, View};

const VIRTUAL_SDCARD: &str = "virtual_sdcard";
const NOT_IN_A_VALUE: [char; 2] = ['#', ';'];

pub struct NeededSection {
    pub name: &'static str,
    pub needed_for: &'static str,
}

pub const NEEDED_SECTIONS: [NeededSection; 4] = [
    NeededSection {
        name: VIRTUAL_SDCARD,
        needed_for: "Klipper prints the files kept here only with",
    },
    NeededSection {
        name: "pause_resume",
        needed_for: "Pausing, resuming and cancelling a print need",
    },
    NeededSection {
        name: "display_status",
        needed_for: "The progress and the messages a slicer writes into its files (M73, M117) need",
    },
    NeededSection {
        name: "exclude_object",
        needed_for: "Cancelling one part of a print, and purging and probing beside labelled parts, need",
    },
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissingSection {
    pub name: &'static str,
    pub warning: String,
}

const DONE_WITHOUT: &str = "exclude_object";

pub fn what_a_print_lacks(has: impl Fn(&str) -> bool) -> Vec<MissingSection> {
    NEEDED_SECTIONS
        .iter()
        .filter(|section| section.name != DONE_WITHOUT && !has(section.name))
        .map(|section| MissingSection {
            name: section.name,
            warning: section.missing(),
        })
        .collect()
}

impl NeededSection {
    fn missing(&self) -> String {
        format!("{} [{}], which is missing.", self.needed_for, self.name)
    }

    pub fn standing(&self, view: View<'_>) -> SectionStanding {
        let Self { name, needed_for } = self;

        let (state, path, words) = match view.section(name) {
            Sight::In(file) => (
                SectionState::There,
                Some(file.to_owned()),
                format!("[{name}] is in {file}."),
            ),

            Sight::OnlyLoaded => (
                SectionState::There,
                None,
                format!("Klipper has [{name}] from a file tillerd cannot read."),
            ),

            Sight::Nowhere => (SectionState::Missing, None, self.missing()),

            Sight::Unknown => (
                SectionState::OutOfSight,
                None,
                format!(
                    "{needed_for} [{name}]. Whether it is there cannot be said: not all files \
                     can be read, and Klipper does not say what is in them."
                ),
            ),
        };

        SectionStanding {
            name: (*name).to_owned(),
            state,
            path,
            words,
        }
    }

    pub fn refusal(&self, gcodes: Option<&str>, lacks_module: bool) -> Option<String> {
        if lacks_module {
            return Some(format!(
                "this Klipper is older than [{}] and would not start with it",
                self.name
            ));
        }

        (self.name == VIRTUAL_SDCARD && gcodes.is_none_or(cannot_be_written)).then(|| {
            "the folder of the G-code files has a name that cannot be written into Klipper's \
             configuration"
                .to_owned()
        })
    }

    pub fn lines(&self, gcodes: Option<&str>) -> Vec<String> {
        let header = format!("[{}]", self.name);

        match gcodes {
            Some(folder) if self.name == VIRTUAL_SDCARD => {
                vec![header, format!("path: {folder}")]
            }

            _ => vec![header],
        }
    }
}

fn cannot_be_written(folder: &str) -> bool {
    folder.contains(NOT_IN_A_VALUE)
        || folder.contains(char::is_control)
        || folder.trim() != folder
        || folder.is_empty()
}
