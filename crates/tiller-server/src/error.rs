use std::{io, net::SocketAddr};

use thiserror::Error;
use tiller_config::ConfigError;
use tiller_files::FilesError;
use tiller_store::StoreError;

use crate::{NamedPathError, RegistryError};

#[derive(Debug, Error)]
pub enum ServerError {
    #[error("the configuration was not loaded")]
    Config(#[from] ConfigError),
    #[error("the api could not be put together")]
    Registry(#[from] RegistryError),
    #[error("there is no home to keep the store in, and `data` under `[files]` names no folder")]
    NoDataFolder,
    #[error("the files cannot be served")]
    Files(#[from] FilesError),
    #[error("the paths of streamers cannot be served")]
    NamedPath(#[from] NamedPathError),
    #[error("the store cannot be used")]
    Store(#[from] StoreError),
    #[error("the system gave no random bytes to make a key of")]
    Randomness(#[source] getrandom::Error),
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
    #[error("nothing answers on {address}")]
    NoAnswer {
        address: SocketAddr,
        #[source]
        source: io::Error,
    },
    #[error("what answers on {address} is out of order: it says {status}")]
    OutOfOrder { address: SocketAddr, status: u16 },
    #[error("the server stopped")]
    Serve(#[source] io::Error),
}
