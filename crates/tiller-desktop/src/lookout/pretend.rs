use std::{cell::RefCell, rc::Rc};

use async_channel::{Receiver, Sender, unbounded};
use gpui::{App, Global, Task};

use super::Sighting;
use crate::error::DesktopError;

pub enum Network {
    Heard(Air),
    Closed,
}

impl Global for Network {}

#[derive(Clone, Default)]
pub struct Air(Rc<RefCell<OnAir>>);

#[derive(Default)]
struct OnAir {
    said: Vec<Sighting>,
    listeners: Vec<Sender<Sighting>>,
}

pub struct Lookout(Option<Receiver<Sighting>>);

impl Network {
    pub fn pretend(cx: &mut App) -> Air {
        let air = Air::default();

        cx.set_global(Self::Heard(air.clone()));
        air
    }
}

impl Air {
    pub fn says(&self, sighting: Sighting) {
        let mut on_air = self.0.borrow_mut();

        for listener in &on_air.listeners {
            let _it_may_have_stopped_listening = listener.try_send(sighting.clone());
        }

        on_air.said.push(sighting);
    }

    pub fn listeners(&self) -> usize {
        let on_air = self.0.borrow();

        on_air
            .listeners
            .iter()
            .filter(|listener| !listener.is_closed())
            .count()
    }

    fn listen(&self) -> Receiver<Sighting> {
        let (listener, heard) = unbounded();
        let mut on_air = self.0.borrow_mut();

        for sighting in &on_air.said {
            let _it_is_listened_to = listener.try_send(sighting.clone());
        }

        on_air.listeners.push(listener);
        heard
    }
}

impl Lookout {
    pub async fn next(&self) -> Option<Sighting> {
        self.0.as_ref()?.recv().await.ok()
    }
}

pub fn look_out(cx: &App) -> Task<Result<Lookout, DesktopError>> {
    Task::ready(match cx.try_global::<Network>() {
        Some(Network::Heard(air)) => Ok(Lookout(Some(air.listen()))),
        None => Ok(Lookout(None)),
        Some(Network::Closed) => Err(DesktopError::CannotLookForPrinters(
            mdns_sd::Error::DaemonShutdown,
        )),
    })
}
