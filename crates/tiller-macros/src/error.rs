use thiserror::Error;

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum ConfigFault {
    #[error("{0} is not there")]
    Missing(String),
    #[error("{file} includes {included}, which is not there, so Klipper does not start")]
    IncludeMissing { file: String, included: String },
    #[error("{0} includes itself, so Klipper does not start")]
    IncludedInItself(String),
    #[error("{file} includes {included}, which is outside of the folder of the configuration")]
    IncludeOutside { file: String, included: String },
    #[error("{file} could not be read: {why}")]
    Refused { file: String, why: String },
    #[error("{0} is not written in UTF-8")]
    NotText(String),
    #[error("more than {limit} files belong to the configuration, and the rest was not read")]
    TooManyFiles { limit: usize },
    #[error("more than {limit} things are wrong in the configuration, and the rest is not listed")]
    TooManyFaults { limit: usize },
    #[error("line {line} of {file} belongs to no section, so Klipper does not start")]
    OutsideOfSections { file: String, line: usize },
    #[error("line {line} of {file} is an option without a value, so Klipper does not start")]
    WithoutAValue { file: String, line: usize },
}

impl ConfigFault {
    pub fn hides_sections(&self) -> bool {
        matches!(
            self,
            Self::IncludeOutside { .. } | Self::Refused { .. } | Self::TooManyFiles { .. }
        )
    }
}
