mod access;
mod database;
mod files;
mod printer;
mod server;

use axum::Router;

use crate::{App, Registry, RegistryError};

type Registration = fn(&mut Registry) -> Result<(), RegistryError>;

const REGISTRATIONS: [Registration; 5] = [
    access::register,
    database::register,
    files::register,
    printer::register,
    server::register,
];

pub fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    REGISTRATIONS
        .into_iter()
        .try_for_each(|register| register(registry))
}

pub fn transfers() -> Router<App> {
    files::transfers()
}
