use crate::FilePath;

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub enum Subject {
    Gcode(FilePath),
    Macro { name: String },
    Configuration(FilePath),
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
}

impl CodeLanguage {
    pub(super) fn is_known(self) -> bool {
        self != Self::Unexplained
    }
}
