mod access;
mod announcements;
mod cameras;
mod data_store;
mod database;
mod extensions;
mod files;
mod history;
mod job_queue;
mod lights;
mod machine;
mod macros;
mod mqtt;
mod notices;
mod octoprint_compat;
mod power;
mod printer;
mod sensors;
mod server;
mod spoolman;
mod timelapse;
mod updates;
mod webcams;
mod wled;

use std::convert::Infallible;

use axum::Router;
use tiller_config::Config;

pub use self::{cameras::StreamerError, files::announce};
pub(crate) use self::{
    database::is_for_every_client,
    files::{PACKED, Packs},
    machine::{PutOff, act_on_service, refuse_to_act_on_service, runs_klipper},
};
use crate::{App, Registry, RegistryError, print, printer_cfg};

type Registration = fn(&mut Registry) -> Result<(), RegistryError>;

const REGISTRATIONS: [Registration; 23] = [
    access::register,
    announcements::register,
    cameras::register,
    data_store::register,
    database::register,
    extensions::register,
    files::register,
    history::register,
    job_queue::register,
    lights::register,
    machine::register,
    macros::register,
    mqtt::register,
    notices::register,
    power::register,
    printer::register,
    sensors::register,
    server::register,
    spoolman::register,
    timelapse::register,
    updates::register,
    webcams::register,
    wled::register,
];

pub fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    REGISTRATIONS
        .into_iter()
        .try_for_each(|register| register(registry))
}

pub fn transfers(config: &Config) -> Router<App> {
    files::transfers()
        .merge(octoprint_compat::transfers())
        .merge(cameras::transfers(&config.cameras))
}

pub async fn end(app: &App) {
    server::stopped_klipper::start_again_before_the_end(app).await;
}

pub async fn run(app: &App) -> Infallible {
    tokio::select! {
        never = Box::pin(files::run(app)) => never,
        never = Box::pin(cameras::run(app)) => never,
        never = data_store::run(app) => never,
        never = history::run(app) => never,
        never = job_queue::run(app) => never,
        never = Box::pin(crate::lights::run(app)) => never,
        never = Box::pin(machine::run(app)) => never,
        never = Box::pin(crate::mqtt::run(app)) => never,
        never = Box::pin(notices::run(app)) => never,
        never = Box::pin(power::run(app)) => never,
        never = print::follow(app) => never,
        never = printer_cfg::follow(app) => never,
        never = Box::pin(sensors::run(app)) => never,
        never = server::stopped_klipper::start_again_what_was_left(app) => never,
        never = Box::pin(spoolman::run(app)) => never,
        never = Box::pin(timelapse::run(app)) => never,
        never = Box::pin(updates::run(app)) => never,
        never = webcams::run(app) => never,
        never = Box::pin(wled::run(app)) => never,
    }
}
