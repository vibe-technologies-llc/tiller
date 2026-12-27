use crate::Session;

#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq)]
pub enum Page {
    #[default]
    Dashboard,
    Files,
    Queue,
    History,
    Console,
    BedMesh,
    Viewer,
    Cameras,
    Timelapse,
    Lights,
    Machine,
    Settings,
}

impl Page {
    pub const ALL: [Self; 12] = [
        Self::Dashboard,
        Self::Files,
        Self::Queue,
        Self::History,
        Self::Console,
        Self::BedMesh,
        Self::Viewer,
        Self::Cameras,
        Self::Timelapse,
        Self::Lights,
        Self::Machine,
        Self::Settings,
    ];

    pub const GROUPS: [(&str, &[Self]); 4] = [
        (
            "Print",
            &[Self::Dashboard, Self::Files, Self::Queue, Self::History],
        ),
        ("Tools", &[Self::Console, Self::BedMesh, Self::Viewer]),
        ("Watch", &[Self::Cameras, Self::Timelapse, Self::Lights]),
        ("Printer", &[Self::Machine, Self::Settings]),
    ];

    pub const MOST_USED: [Self; 4] = [Self::Dashboard, Self::Files, Self::Console, Self::Cameras];

    pub const NOT_BUILT_YET: &str = "Not built yet";

    pub fn title(self) -> &'static str {
        match self {
            Self::Dashboard => "Dashboard",
            Self::Files => "Files",
            Self::Queue => "Queue",
            Self::History => "History",
            Self::Console => "Console",
            Self::BedMesh => "Bed mesh",
            Self::Viewer => "G-code viewer",
            Self::Cameras => "Cameras",
            Self::Timelapse => "Time-lapse",
            Self::Lights => "Lights",
            Self::Machine => "Machine",
            Self::Settings => "Settings",
        }
    }

    pub fn will_hold(self) -> &'static str {
        match self {
            Self::Dashboard => "The print, temperatures and movement will be here.",
            Self::Files => "G-code files, Klipper's configuration and its logs will be here.",
            Self::Queue => "Prints lined up to run one after another will be here.",
            Self::History => "Finished prints, with time and filament, will be here.",
            Self::Console => "What is sent to Klipper, and what it answers, will be here.",
            Self::BedMesh => "The measured shape of the bed will be here.",
            Self::Viewer => "The toolpaths of a file, layer by layer, will be here.",
            Self::Cameras => "The printer's cameras will be here.",
            Self::Timelapse => "Short videos of your prints will be here.",
            Self::Lights => "Strips of lights that follow a print will be here.",
            Self::Machine => "The computer's load, its services, devices and logs will be here.",
            Self::Settings => "Themes, units and presets will be here.",
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            Self::Dashboard => "dashboard",
            Self::Files => "files",
            Self::Queue => "queue",
            Self::History => "history",
            Self::Console => "console",
            Self::BedMesh => "bed-mesh",
            Self::Viewer => "viewer",
            Self::Cameras => "cameras",
            Self::Timelapse => "timelapse",
            Self::Lights => "lights",
            Self::Machine => "machine",
            Self::Settings => "settings",
        }
    }

    pub fn is_offered(self, session: &Session) -> bool {
        self != Self::Lights || session.lights().has_strips()
    }

    pub fn from_slug(slug: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|page| page.slug() == slug)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_is_found_by_its_own_slug() {
        for page in Page::ALL {
            assert_eq!(Page::from_slug(page.slug()), Some(page));
        }
    }

    #[test]
    fn the_groups_hold_every_page_once_and_in_their_order() {
        let grouped = Page::GROUPS
            .iter()
            .flat_map(|(_, pages)| pages.iter().copied())
            .collect::<Vec<_>>();

        assert_eq!(grouped, Page::ALL);
    }
}
