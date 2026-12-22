use thiserror::Error;

#[derive(Debug, Error)]
pub enum DesktopError {
    #[error("there is no page named {0:?}")]
    UnknownPage(String),
}
