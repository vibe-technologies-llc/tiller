mod access;
mod database;
mod files;
mod machine;
mod printer;
mod server;

use std::convert::Infallible;

use axum::Router;

use crate::{App, Registry, RegistryError};

type Registration = fn(&mut Registry) -> Result<(), RegistryError>;

const REGISTRATIONS: [Registration; 6] = [
    access::register,
    database::register,
    files::register,
    machine::register,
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

pub async fn run(app: &App) -> Infallible {
    files::run(app).await
}
