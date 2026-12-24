use async_channel::{Receiver, Sender, unbounded};
use gpui::{App, Global, Task};

use super::Sighting;
use crate::error::DesktopError;

pub enum Network {
    Heard(Receiver<Sighting>),
    Closed,
}

impl Global for Network {}

pub struct Lookout(Option<Receiver<Sighting>>);

impl Network {
    pub fn pretend(cx: &mut App) -> Sender<Sighting> {
        let (announces, network) = unbounded();

        cx.set_global(Self::Heard(network));
        announces
    }
}

impl Lookout {
    pub async fn next(&self) -> Option<Sighting> {
        self.0.as_ref()?.recv().await.ok()
    }
}

pub fn look_out(cx: &App) -> Task<Result<Lookout, DesktopError>> {
    Task::ready(match cx.try_global::<Network>() {
        Some(Network::Heard(network)) => Ok(Lookout(Some(network.clone()))),
        None => Ok(Lookout(None)),
        Some(Network::Closed) => Err(DesktopError::CannotLookForPrinters(
            mdns_sd::Error::DaemonShutdown,
        )),
    })
}
