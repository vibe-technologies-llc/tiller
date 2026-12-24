mod desk;
mod item;
mod menu;
mod notices;

use std::{sync::Arc, thread};

use async_channel::Sender;

use self::desk::Desk;
use crate::{Bus, Face, Notice, OnEvent, TrayError, TrayEvent};

const THREAD: &str = "tray";

pub struct Tray {
    orders: Sender<Order>,
}

enum Order {
    Show(Option<Face>),
    Tell(Notice),
}

impl Tray {
    pub fn open(bus: Bus, on_event: OnEvent) -> Result<Self, TrayError> {
        let (orders, taken) = async_channel::unbounded();

        thread::Builder::new()
            .name(THREAD.to_owned())
            .spawn(move || {
                let on_event = Arc::new(on_event);
                let work = Desk::work(&bus, taken, Arc::clone(&on_event));

                if let Err(trouble) = zbus::block_on(work) {
                    on_event(TrayEvent::Disappeared);
                    on_event(TrayEvent::Trouble(trouble));
                }
            })
            .map_err(TrayError::NoThread)?;

        Ok(Self { orders })
    }

    #[allow(clippy::unnecessary_wraps)]
    pub fn show(&mut self, face: Option<Face>) -> Result<(), TrayError> {
        self.order(Order::Show(face));
        Ok(())
    }

    #[allow(clippy::unnecessary_wraps)]
    pub fn tell(&self, notice: Notice) -> Option<Notice> {
        self.order(Order::Tell(notice));
        None
    }

    fn order(&self, order: Order) {
        let _nobody_is_left_to_carry_it_out = self.orders.try_send(order);
    }
}

#[cfg(test)]
mod tests;
