use std::path::PathBuf;

use hyper::StatusCode;
use rumqttc::{ConnectReturnCode, ConnectionError};
use thiserror::Error;
use tokio_rustls::rustls::{self, pki_types::pem};

use crate::WayOutError;

#[derive(Debug, Error)]
pub enum MqttError {
    #[error("there is no connection to the broker")]
    NotConnected,
    #[error(transparent)]
    Unreached(#[from] WayOutError),
    #[error("its certificate at {} could not be read", path.display())]
    CertificateUnreadable {
        path: PathBuf,
        #[source]
        source: pem::Error,
    },
    #[error("{} holds no certificate", path.display())]
    CertificateMissing { path: PathBuf },
    #[error("the certificate at {} cannot be trusted", path.display())]
    CertificateUnfit {
        path: PathBuf,
        #[source]
        source: rustls::Error,
    },
    #[error("it does not take MQTT 3.1.1")]
    OtherProtocol,
    #[error("it does not take the client id")]
    ClientIdRefused,
    #[error("it refused the login")]
    LoginRefused,
    #[error("it lets us in, but not now")]
    Unavailable,
    #[error("the connection ended")]
    Ended(#[source] Box<ConnectionError>),
    #[error("a message has {largest} bytes at most")]
    TooLarge { largest: usize },
    #[error("MQTT Publish Timed Out")]
    PublishTookTooLong,
    #[error("MQTT Subscribe Timed Out")]
    HeardNothing,
    #[error("Too many wait for a message already")]
    TooManyWait,
    #[error("tillerd is ending")]
    Ending,
}

impl MqttError {
    pub fn status(&self) -> StatusCode {
        match self {
            Self::PublishTookTooLong | Self::HeardNothing => StatusCode::GATEWAY_TIMEOUT,
            Self::TooLarge { .. } => StatusCode::PAYLOAD_TOO_LARGE,
            Self::TooManyWait => StatusCode::TOO_MANY_REQUESTS,

            Self::NotConnected
            | Self::Unreached(_)
            | Self::CertificateUnreadable { .. }
            | Self::CertificateMissing { .. }
            | Self::CertificateUnfit { .. }
            | Self::OtherProtocol
            | Self::ClientIdRefused
            | Self::LoginRefused
            | Self::Unavailable
            | Self::Ended(_)
            | Self::Ending => StatusCode::SERVICE_UNAVAILABLE,
        }
    }
}

impl From<ConnectionError> for MqttError {
    fn from(error: ConnectionError) -> Self {
        match error {
            ConnectionError::ConnectionRefused(code) => match code {
                ConnectReturnCode::RefusedProtocolVersion => Self::OtherProtocol,
                ConnectReturnCode::BadClientId => Self::ClientIdRefused,

                ConnectReturnCode::BadUserNamePassword | ConnectReturnCode::NotAuthorized => {
                    Self::LoginRefused
                }

                ConnectReturnCode::ServiceUnavailable | ConnectReturnCode::Success => {
                    Self::Unavailable
                }
            },

            other => Self::Ended(Box::new(other)),
        }
    }
}
