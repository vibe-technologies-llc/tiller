mod access;
mod data_store;
mod database;
mod files;
mod history;
mod job_queue;
mod machine;
mod octoprint_compat;
mod printer;
mod server;
mod webcams;

use std::convert::Infallible;

use axum::Router;

use crate::{App, Registry, RegistryError, print};

type Registration = fn(&mut Registry) -> Result<(), RegistryError>;

const REGISTRATIONS: [Registration; 10] = [
    access::register,
    data_store::register,
    database::register,
    files::register,
    history::register,
    job_queue::register,
    machine::register,
    printer::register,
    server::register,
    webcams::register,
];

pub fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    REGISTRATIONS
        .into_iter()
        .try_for_each(|register| register(registry))
}

pub fn transfers() -> Router<App> {
    files::transfers().merge(octoprint_compat::transfers())
}

pub async fn run(app: &App) -> Infallible {
    tokio::select! {
        never = files::run(app) => never,
        never = data_store::run(app) => never,
        never = history::run(app) => never,
        never = job_queue::run(app) => never,
        never = print::follow(app) => never,
    }
}
