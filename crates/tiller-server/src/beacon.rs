mod error;
mod identity;
mod reach;

use std::{
    convert::Infallible,
    future::pending,
    net::{IpAddr, SocketAddr},
    time::Duration,
};

use mdns_sd::{
    DaemonEvent, DaemonStatus, IfKind, Receiver, RunningState, ServiceDaemon, ServiceInfo,
};
use tokio::{task::spawn_blocking, time::timeout};

pub use self::{error::BeaconError, reach::Announcing};
use self::{identity::Identity, reach::Reach};
use crate::{App, api_error::in_full, app::MOONRAKER_VERSION};

const MOONRAKER: &str = "_moonraker._tcp.local.";

pub struct Beacon {
    daemon: ServiceDaemon,
    events: Receiver<DaemonEvent>,
}

impl Beacon {
    pub async fn light(app: &App, listening: SocketAddr) -> Option<Self> {
        if !app.config().server.announce {
            return None;
        }

        let reach = Reach::of(app.host().announcing(), listening)?;
        let identity = identity_of(app, listening.port()).await;
        let instance = identity.instance.clone();

        let lit = spawn_blocking(move || Self::start(reach, &identity, listening.port()))
            .await
            .unwrap_or(Err(BeaconError::BrokenOff));

        match lit {
            Ok(beacon) => {
                tracing::info!(
                    name = instance,
                    "this printer is announced to the apps on its network"
                );
                Some(beacon)
            }

            Err(error) => {
                tracing::warn!(
                    error = in_full(&error),
                    "apps cannot find this printer by themselves, only by its address"
                );
                None
            }
        }
    }

    fn start(reach: Reach, identity: &Identity, port: u16) -> Result<Self, BeaconError> {
        let daemon = match reach {
            Reach::OnlyThisComputer { port } => ServiceDaemon::new_with_port(port),
            Reach::EveryNetwork { .. } | Reach::TheNetworkOf(_) => ServiceDaemon::new(),
        };
        let beacon = {
            let daemon = daemon.map_err(BeaconError::NoMulticast)?;
            let events = daemon.monitor().map_err(BeaconError::NoMulticast)?;

            Self { daemon, events }
        };

        beacon
            .stay_within(reach)
            .map_err(BeaconError::NoMulticast)?;

        beacon
            .daemon
            .register(announcement(reach, identity, port).map_err(BeaconError::NotTaken)?)
            .map_err(BeaconError::NotTaken)?;

        Ok(beacon)
    }

    fn stay_within(&self, reach: Reach) -> Result<(), mdns_sd::Error> {
        let daemon = &self.daemon;

        match reach {
            Reach::EveryNetwork { has_ipv6 } => {
                daemon.disable_interface(vec![IfKind::LoopbackV4, IfKind::LoopbackV6])?;

                if !has_ipv6 {
                    daemon.disable_interface(IfKind::IPv6)?;
                }

                Ok(())
            }

            Reach::TheNetworkOf(address) => {
                daemon.disable_interface(IfKind::All)?;
                daemon.enable_interface(address)
            }

            Reach::OnlyThisComputer { .. } => {
                daemon.disable_interface(IfKind::All)?;
                daemon.enable_interface(IfKind::LoopbackV4)
            }
        }
    }

    pub async fn keep(beacon: Option<&Self>) -> Infallible {
        if let Some(beacon) = beacon {
            beacon.say_if_nobody_can_hear_it().await;
            beacon.tell_of_troubles().await;
        }

        pending().await
    }

    async fn say_if_nobody_can_hear_it(&self) {
        let Ok(asked) = self.daemon.status() else {
            return;
        };

        if let Ok(DaemonStatus::Running(state)) = asked.recv_async().await
            && !is_heard(&state)
        {
            tracing::warn!(
                "no network here takes multicast yet, so apps cannot find this printer by themselves"
            );
        }
    }

    async fn tell_of_troubles(&self) {
        let mut told = None;

        while let Ok(event) = self.events.recv_async().await {
            match event {
                DaemonEvent::NameChange(change) => tracing::info!(
                    name = change.new_name,
                    "another one on this network has that name, so this printer took a new one"
                ),

                DaemonEvent::Error(error) if told.as_ref() != Some(&error) => {
                    tracing::warn!(%error, "announcing this printer meets trouble");
                    told = Some(error);
                }

                _ => {}
            }
        }

        tracing::warn!("this printer is not announced any more");
    }

    pub async fn put_out(self, within: Duration) {
        if let Ok(is_out) = self.daemon.shutdown() {
            let _it_may_take_too_long = timeout(within, is_out.recv_async()).await;
        }
    }
}

impl Drop for Beacon {
    fn drop(&mut self) {
        let _it_may_be_out_already = self.daemon.shutdown();
    }
}

fn is_heard(state: &RunningState) -> bool {
    state
        .enabled_intfs()
        .iter()
        .flat_map(|interface| [interface.ipv4(), interface.ipv6()])
        .flatten()
        .any(mdns_sd::Membership::is_joined)
}

fn announcement(
    reach: Reach,
    identity: &Identity,
    port: u16,
) -> Result<ServiceInfo, mdns_sd::Error> {
    let told = [
        ("uuid", identity.uuid.to_string()),
        ("https_port", String::new()),
        ("version", MOONRAKER_VERSION.to_owned()),
        ("route_prefix", String::new()),
    ];
    let addresses: &[IpAddr] = match &reach {
        Reach::TheNetworkOf(address) => &[*address],
        Reach::EveryNetwork { .. } | Reach::OnlyThisComputer { .. } => &[],
    };

    let announcement = ServiceInfo::new(
        MOONRAKER,
        &identity.instance,
        &identity.host,
        addresses,
        port,
        &told[..],
    )?;

    Ok(if addresses.is_empty() {
        announcement.enable_addr_auto()
    } else {
        announcement
    })
}

pub(crate) async fn identity_of(app: &App, port: u16) -> Identity {
    let machine = app.host().machine();

    let host_name = machine.host_name().await.ok().flatten();
    let machine_id = machine.machine_id().await.ok().flatten();
    let data = app.config().files.data_folder();

    Identity::of(
        host_name.as_deref(),
        machine_id.as_deref(),
        data.as_deref(),
        port,
    )
}
