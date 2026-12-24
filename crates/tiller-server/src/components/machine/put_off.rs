use parking_lot::Mutex;
use tiller_machine::PowerAction;
use tiller_protocol::{
    Notification,
    calls::power::{DeviceAfterPrint, PowerAfterPrint, PowerChange, WaitingPower},
};
use tokio::time::Instant;

use super::after_print::{AfterPrint, Deed, Step};
use crate::{App, print::Sight};

#[derive(Debug, Default)]
pub struct PutOff(Mutex<Vec<AfterPrint>>);

#[derive(Debug, Default)]
pub struct Found {
    pub decided: Vec<(Deed, Step)>,
    pub look_at: Option<Instant>,
}

impl PutOff {
    pub fn is_any(&self) -> bool {
        !self.0.lock().is_empty()
    }

    pub fn is(&self, deed: &Deed) -> bool {
        self.0.lock().iter().any(|wish| wish.deed == *deed)
    }

    pub fn told(&self) -> WaitingPower {
        told_of(&self.0.lock())
    }

    pub fn until_the_print_is_over(&self, app: &App, wish: AfterPrint) {
        self.change(app, |wishes| {
            wishes.retain(|other| !wish.deed.takes_the_place_of(&other.deed));
            wishes.push(wish);
            wishes.sort_by_key(|wish| wish.deed.is_the_last_to_be_done());
        });
    }

    pub fn call_off(&self, app: &App) -> Vec<Deed> {
        self.change(app, |wishes| {
            wishes.drain(..).map(|wish| wish.deed).collect()
        })
    }

    pub fn is_settled_by(&self, app: &App, deed: &Deed) {
        self.change(app, |wishes| {
            wishes.retain(|other| !deed.takes_the_place_of(&other.deed));
        });
    }

    pub fn look(&self, app: &App, sight: &Sight, is_a_print_on: bool, now: Instant) -> Found {
        self.change(app, |wishes| {
            let mut found = Found::default();

            wishes.retain_mut(|wish| match wish.look(sight, is_a_print_on, now) {
                Step::WaitUntil(moment) => {
                    found.look_at = Some(found.look_at.map_or(moment, |other| other.min(moment)));
                    true
                }

                decided => {
                    found.decided.push((wish.deed.clone(), decided));
                    false
                }
            });

            found
        })
    }

    fn change<T>(&self, app: &App, change: impl FnOnce(&mut Vec<AfterPrint>) -> T) -> T {
        let mut wishes = self.0.lock();

        let before = told_of(&wishes);
        let changed = change(&mut wishes);
        let now = told_of(&wishes);

        if now != before {
            app.notify(&Notification::WaitingPowerChanged { now });
        }

        changed
    }
}

fn told_of(wishes: &[AfterPrint]) -> WaitingPower {
    let mut told = WaitingPower::default();

    for wish in wishes {
        let filename = wish.file().to_owned();

        match &wish.deed {
            Deed::Computer(action) => {
                told.waiting = Some(PowerAfterPrint {
                    change: match action {
                        PowerAction::ShutDown => PowerChange::Shutdown,
                        PowerAction::Reboot => PowerChange::Reboot,
                    },
                    filename,
                });
            }

            Deed::SwitchOff(device) => told.devices.push(DeviceAfterPrint {
                device: device.clone(),
                filename,
            }),
        }
    }

    told
}
