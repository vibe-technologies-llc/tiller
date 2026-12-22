use thiserror::Error;

#[derive(Debug, PartialEq, Eq, Error)]
pub enum LinkError {
    #[error("{0:?} is not an address of a printer")]
    NotAnAddress(String),
}
