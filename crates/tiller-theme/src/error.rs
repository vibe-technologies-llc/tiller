use thiserror::Error;

#[derive(Debug, Error)]
pub enum ThemeError {
    #[error("{0:?} is not a colour written as #rrggbb")]
    NotAColour(String),
    #[error("the theme could not be read")]
    Unreadable(#[from] toml::de::Error),
}
