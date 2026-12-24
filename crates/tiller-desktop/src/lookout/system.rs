use gpui::{App, AppContext as _, Task};
use mdns_sd::{Receiver, ScopedIp, ServiceDaemon, ServiceEvent, instance_name_unescaped};
use tiller_client::Announced;

use super::Sighting;
use crate::error::DesktopError;

const MOONRAKER: &str = "_moonraker._tcp.local.";
const ROUTE_PREFIX: &str = "route_prefix";
const UUID: &str = "uuid";

pub struct Lookout {
    daemon: ServiceDaemon,
    events: Receiver<ServiceEvent>,
}

impl Lookout {
    fn start() -> Result<Self, mdns_sd::Error> {
        let daemon = ServiceDaemon::new()?;

        match daemon.browse(MOONRAKER) {
            Ok(events) => Ok(Self { daemon, events }),

            Err(error) => {
                let _it_answers_nobody = daemon.shutdown();

                Err(error)
            }
        }
    }

    pub async fn next(&self) -> Option<Sighting> {
        loop {
            match self.events.recv_async().await.ok()? {
                ServiceEvent::ServiceResolved(found) => {
                    let route_prefix = found.get_property_val_str(ROUTE_PREFIX);

                    let uuid = found.get_property_val_str(UUID);

                    return Some(Sighting::Appears(Announced {
                        name: instance_name_unescaped(&found.fullname),
                        addresses: found.addresses.iter().map(ScopedIp::to_ip_addr).collect(),
                        port: found.port,
                        route_prefix: route_prefix.unwrap_or_default().to_owned(),
                        uuid: uuid.unwrap_or_default().to_owned(),
                        id: found.fullname,
                    }));
                }

                ServiceEvent::ServiceRemoved(_, id) => return Some(Sighting::Leaves(id)),
                _ => {}
            }
        }
    }
}

impl Drop for Lookout {
    fn drop(&mut self) {
        let _it_may_have_ended = self.daemon.shutdown();
    }
}

pub fn look_out(cx: &App) -> Task<Result<Lookout, DesktopError>> {
    cx.background_spawn(async { Lookout::start().map_err(DesktopError::CannotLookForPrinters) })
}
