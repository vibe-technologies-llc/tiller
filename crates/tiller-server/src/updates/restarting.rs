use std::sync::Arc;

use futures_util::future::join;
use tiller_firmware::Snapshot;
use tiller_machine::{MachineError, ServiceAction, ServiceKind};
use tiller_protocol::KlippyState;
use tokio::time::timeout;

use super::{UpdateError, places::Place, telling::Telling};
use crate::{
    ApiError, App,
    components::{act_on_service, runs_klipper},
    host::find_klippers_unit,
    print::{klippers_beside_ours, refuse_if_one_prints},
};

pub(super) async fn refuse_if_anything_prints(app: &App) -> Result<(), ApiError> {
    find_klippers_unit(app).await?;

    let others = klippers_beside_ours(app).await?;
    let (ours, theirs) = join(
        app.print().refuse_if_on(),
        refuse_if_one_prints(app, &others),
    )
    .await;

    ours.and(theirs)
        .map_err(|error| UpdateError::PrintIsOn(Box::new(error)).into())
}

pub(super) async fn refuse_unfit_services(app: &App, place: &Place) -> Result<(), ApiError> {
    let machine = app.host().machine();
    let is_connected = app
        .firmware()
        .read(|snapshot| snapshot.state != KlippyState::Disconnected);

    for name in &place.services {
        let service = machine.service(name).await?;

        if service.kind == ServiceKind::Ours {
            return Err(MachineError::OwnService(ServiceAction::Restart).into());
        }

        if service.kind == ServiceKind::Klipper && is_connected && machine.klippers_unit().is_none()
        {
            return Err(ApiError::KlippersServiceUnknown);
        }
    }

    Ok(())
}

pub(super) async fn restart_services(
    app: &App,
    services: &[String],
    telling: &Telling<'_>,
) -> Result<(), ApiError> {
    let ours = app.host().machine().klippers_unit();

    for service in services {
        let link = runs_klipper(app, service)
            .await
            .then(|| Link::that_stands(app))
            .flatten()
            .filter(|_| ours.as_ref() == Some(service));

        telling.say(format!("Restarting {service}..."));
        act_on_service(app, ServiceAction::Restart, service).await?;

        if let Some(link) = link {
            link.comes_back(app).await?;
        }
    }

    Ok(())
}

struct Link(Option<Arc<Snapshot>>);

impl Link {
    fn that_stands(app: &App) -> Option<Self> {
        app.firmware().read(|snapshot| {
            (snapshot.state != KlippyState::Disconnected)
                .then(|| Self(snapshot.before_the_link_went.clone()))
        })
    }

    fn was_renewed(&self, snapshot: &Snapshot) -> bool {
        let went = match (&self.0, &snapshot.before_the_link_went) {
            (Some(before), Some(now)) => !Arc::ptr_eq(before, now),
            (before, now) => before.is_some() != now.is_some(),
        };

        went && snapshot.state != KlippyState::Disconnected
    }

    async fn comes_back(self, app: &App) -> Result<(), ApiError> {
        let within = app.limits().updates.klipper_back_within;
        let mut snapshots = app.firmware().watch();

        timeout(
            within,
            snapshots.wait_for(|snapshot| self.was_renewed(snapshot)),
        )
        .await
        .map(drop)
        .map_err(|_| {
            UpdateError::KlipperStaysAway {
                seconds: within.as_secs(),
            }
            .into()
        })
    }
}
