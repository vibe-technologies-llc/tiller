use thiserror::Error;

#[derive(Debug, Error)]
pub enum ThemeError {
    #[error("{0:?} is not a colour written as #rrggbb")]
    NotAColour(String),
    #[error("a theme is {most} bytes at most, and this file has {found}")]
    TooLarge { found: usize, most: usize },
    #[error("the theme could not be read")]
    Unreadable(#[from] toml::de::Error),
    #[error("the theme could not be written")]
    Unwritable(#[from] toml::ser::Error),
}
