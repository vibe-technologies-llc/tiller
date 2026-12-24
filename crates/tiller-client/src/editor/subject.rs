use crate::{FilePath, Page};

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub enum Subject {
    Gcode(FilePath),
    Macro { name: String },
    Configuration(FilePath),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WayBack {
    Page(Page),
    Folder(FilePath),
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum CodeLanguage {
    Gcode,
    Macro,
    Unexplained,
}

impl Subject {
    pub fn of_a_file(path: &FilePath) -> Option<Self> {
        path.has_toolpaths().then(|| Self::Gcode(path.clone()))
    }

    pub fn language(&self) -> CodeLanguage {
        match self {
            Self::Gcode(_) => CodeLanguage::Gcode,
            Self::Macro { .. } => CodeLanguage::Macro,
            Self::Configuration(_) => CodeLanguage::Unexplained,
        }
    }

    pub fn title(&self) -> &str {
        match self {
            Self::Gcode(path) | Self::Configuration(path) => path.name(),
            Self::Macro { name } => name,
        }
    }

    pub fn way_back(&self) -> WayBack {
        match self {
            Self::Macro { .. } => WayBack::Page(Page::Dashboard),

            Self::Gcode(path) | Self::Configuration(path) => {
                WayBack::Folder(path.parent().unwrap_or_default())
            }
        }
    }
}

impl WayBack {
    pub fn label(&self) -> String {
        match self {
            Self::Page(page) => format!("← {}", page.title()),
            Self::Folder(folder) => format!("← {}", folder.title()),
        }
    }
}

impl CodeLanguage {
    pub(super) fn is_known(self) -> bool {
        self != Self::Unexplained
    }
}
