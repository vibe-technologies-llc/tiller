use std::convert::Infallible;

use super::start;
use crate::{
    App,
    job_queue::{self, Queue},
    offered::OfferedToMacros,
};

const PAUSE: &str = "pause_job_queue";
const START: &str = "start_job_queue";

pub async fn run(app: &App) -> Infallible {
    let mut pause = OfferedToMacros::named(app, PAUSE);
    let mut started = OfferedToMacros::named(app, START);

    loop {
        tokio::select! {
            biased;

            () = started.is_called() => drop(tokio::spawn(start(app))),
            () = pause.is_called() => job_queue::change(app, Queue::pause),
        }
    }
}
