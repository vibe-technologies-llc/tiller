use std::{io, net::SocketAddr};

use thiserror::Error;
use tiller_config::ConfigError;

use crate::RegistryError;

#[derive(Debug, Error)]
pub enum ServerError {
    #[error("the configuration was not loaded")]
    Config(#[from] ConfigError),
    #[error("the api could not be put together")]
    Registry(#[from] RegistryError),
    #[error("the runtime could not start")]
    Runtime(#[source] io::Error),
    #[error("the signals to stop could not be watched")]
    Signals(#[source] io::Error),
    #[error("could not listen on {address}")]
    Listen {
        address: SocketAddr,
        #[source]
        source: io::Error,
    },
    #[error("the server stopped")]
    Serve(#[source] io::Error),
}
