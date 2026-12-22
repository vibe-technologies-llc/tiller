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
    Machine,
    Settings,
}

impl Page {
    pub const ALL: [Self; 10] = [
        Self::Dashboard,
        Self::Files,
        Self::Queue,
        Self::History,
        Self::Console,
        Self::BedMesh,
        Self::Viewer,
        Self::Cameras,
        Self::Machine,
        Self::Settings,
    ];

    pub const MOST_USED: [Self; 4] = [Self::Dashboard, Self::Files, Self::Console, Self::Cameras];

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
            Self::Machine => "Machine",
            Self::Settings => "Settings",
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
            Self::Machine => "machine",
            Self::Settings => "settings",
        }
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
}
