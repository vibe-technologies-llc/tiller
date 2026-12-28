mod error;
mod following;
mod on_klippers_pins;
mod state;
mod stored;
mod telling;
mod wled;

use std::{collections::BTreeMap, convert::Infallible, future::pending};

use futures_util::future::join_all;
use parking_lot::Mutex;
use tiller_config::WledSection;
use tiller_protocol::{
    calls::lights::{LightsStatus, StripKind},
    lights::{LightsError, LightsSettings},
};
use tiller_store::{Store, StoreError};
use tokio::{sync::watch, time::Instant};

pub use self::error::{LightTrouble, StripError};
use self::state::{State, Strip, WLED};
pub(crate) use self::{
    state::Preview,
    wled::{Asked, Controller},
};
use crate::{ApiError, App, Host, Limits};

pub struct Lights {
    state: Mutex<State>,
    woken: watch::Sender<()>,
    controllers: BTreeMap<String, Controller>,
}

impl Lights {
    pub fn open(
        store: &Store,
        controllers: &BTreeMap<String, WledSection>,
        host: &Host,
        limits: &Limits,
    ) -> Self {
        let mut state = State::new(stored::settings(store));

        for name in controllers.keys() {
            state.strip_or_insert(&id_of_wled(name), || Strip::new(name, StripKind::Wled));
        }

        state.begin_telling(Instant::now());

        Self {
            state: Mutex::new(state),
            woken: watch::Sender::new(()),
            controllers: controllers
                .iter()
                .map(|(name, section)| {
                    let controller =
                        Controller::new(name, section.clone(), host.way_out().clone(), limits);

                    (name.clone(), controller)
                })
                .collect(),
        }
    }

    pub fn follow_a_restore(&self, store: &Store) {
        self.change(|state| state.replace_settings(stored::settings(store)));
    }

    pub fn controllers(&self) -> &BTreeMap<String, Controller> {
        &self.controllers
    }

    pub fn told(&self) -> LightsStatus {
        self.state.lock().answered(Instant::now())
    }

    pub(super) fn next_to_tell(&self) -> Option<LightsStatus> {
        self.state.lock().next_to_tell(Instant::now())
    }

    pub(crate) fn change<T>(&self, change: impl FnOnce(&mut State) -> T) -> T {
        let changed = change(&mut self.state.lock());

        self.woken.send_replace(());

        changed
    }

    fn quietly<T>(&self, change: impl FnOnce(&mut State) -> T) -> T {
        change(&mut self.state.lock())
    }

    fn read<T>(&self, look: impl FnOnce(&State) -> T) -> T {
        look(&self.state.lock())
    }

    fn woken(&self) -> watch::Receiver<()> {
        self.woken.subscribe()
    }
}

pub(crate) fn id_of_wled(name: &str) -> String {
    format!("{WLED} {name}")
}

pub(crate) async fn change_settings<F>(app: &App, change: F) -> Result<(), ApiError>
where
    F: FnOnce(&mut LightsSettings) -> Result<(), StripError> + Send + 'static,
{
    let of_app = app.clone();

    app.store()
        .write(move |store| {
            let lights = of_app.lights();
            let mut settings = lights.read(|state| state.settings().clone());

            change(&mut settings)?;
            settings
                .refuse_what_is_unfit()
                .map_err(|unfit: LightsError| StripError::Unfit(unfit))?;
            store.keep_lights(&serde_json::to_value(&settings).map_err(StoreError::from)?)?;
            lights.change(|state| state.replace_settings(settings));

            Ok(())
        })
        .await
}

pub(crate) fn refuse_unknown(app: &App, strip: &str) -> Result<(), StripError> {
    if app.lights().read(|state| state.is_known(strip)) {
        Ok(())
    } else {
        Err(StripError::Unknown(strip.to_owned()))
    }
}

pub(crate) async fn run(app: &App) -> Infallible {
    tokio::select! {
        never = Box::pin(following::follow_the_printer(app)) => never,
        never = Box::pin(on_klippers_pins::light(app)) => never,
        never = telling::tell_the_apps(app) => never,
        never = Box::pin(light_every_wled(app)) => never,
    }
}

async fn light_every_wled(app: &App) -> Infallible {
    join_all(
        app.lights()
            .controllers()
            .values()
            .map(|controller| wled::light(app, controller)),
    )
    .await;

    pending().await
}
