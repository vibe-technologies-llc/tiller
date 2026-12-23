use std::io;

use thiserror::Error;
use tokio_rustls::rustls;
use tokio_tungstenite::tungstenite;

use crate::Address;

#[derive(Debug, Error)]
pub enum LinkError {
    #[error("{0:?} is not an address of a printer")]
    NotAnAddress(String),
    #[error("encryption could not be set up")]
    EncryptionUnavailable(#[source] rustls::Error),
    #[error("the connection's runtime could not be started")]
    RuntimeNotStarted(#[source] io::Error),
    #[error("the connection's thread could not be started")]
    ThreadNotStarted(#[source] io::Error),

    #[error("no machine named {host} was found")]
    NameNotFound {
        host: String,
        #[source]
        source: io::Error,
    },
    #[error("{0} refused the connection: nothing is listening there")]
    Refused(Address),
    #[error("{address} could not be reached")]
    Unreachable {
        address: Address,
        #[source]
        source: io::Error,
    },
    #[error("{0} did not answer in time")]
    TimedOut(Address),

    #[error("{0} does not speak https")]
    NotEncrypted(Address),
    #[error("the certificate of {0} has expired")]
    CertificateExpired(Address),
    #[error("the certificate of {0} is not valid yet, or this device's clock is wrong")]
    CertificateNotValidYet(Address),
    #[error("the certificate {0} shows was made for another name")]
    CertificateForAnotherName(Address),
    #[error("the certificate of {address} is not trusted")]
    CertificateNotTrusted {
        address: Address,
        #[source]
        source: rustls::Error,
    },
    #[error("no encrypted connection to {address} could be agreed on")]
    EncryptionFailed {
        address: Address,
        #[source]
        source: io::Error,
    },

    #[error("what answers at {0} is not a printer's server")]
    NotAPrintersServer(Address),
    #[error("the server at {0} does not let this app in")]
    Unauthorised(Address),
    #[error("{0} answers, but the printer's server behind it does not")]
    NothingBehindProxy(Address),
    #[error("{address} sends visitors on to {location:?}")]
    Redirected { address: Address, location: String },
    #[error("the server at {address} turned the connection down with status {status}")]
    TurnedDown { address: Address, status: u16 },
    #[error("the server at {address} has nothing at {path}")]
    NothingThere { address: Address, path: String },

    #[error("the server closed the connection")]
    ServerLeft,
    #[error("the server fell silent")]
    Silent,
    #[error("the server stopped taking what is sent to it")]
    NotReading,
    #[error("the server sent more at once than this app takes")]
    TooLarge,
    #[error("the connection broke")]
    Broken(#[source] Box<tungstenite::Error>),
}
