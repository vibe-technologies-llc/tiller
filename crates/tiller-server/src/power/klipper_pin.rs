use std::time::Duration;

use tiller_config::KlipperObject;
use tiller_firmware::{Firmware, Hold, Snapshot};
use tiller_protocol::{KlippyState, StatusTree, calls::printer::ObjectSelection};
use tokio::time::timeout;

use super::{DeviceTrouble, Switch, Switched, until_it_follows};
use crate::{ApiError, App, klipper};

#[derive(Debug)]
pub struct KlipperPin {
    object: KlipperObject,
    longest: Duration,
    _hold: Hold,
}

impl KlipperPin {
    pub fn new(firmware: &dyn Firmware, object: KlipperObject, longest: Duration) -> Self {
        Self {
            _hold: firmware.hold(value_of(&object)),
            object,
            longest,
        }
    }

    pub fn shown_by(&self, snapshot: &Snapshot) -> Result<Switch, DeviceTrouble> {
        refuse_unless_ready(snapshot.state)?;

        let name = self.object.to_string();
        let is_to_be_told_yet = snapshot.objects.is_empty() || snapshot.objects.contains(&name);

        match self.value_in(&snapshot.status) {
            Some(state) => Ok(state),

            None if is_to_be_told_yet && snapshot.status.raw(&name).is_none() => {
                Err(DeviceTrouble::KlipperNotReady)
            }

            None => Err(DeviceTrouble::MissingInKlipper(name)),
        }
    }

    pub async fn look(&self, app: &App) -> Result<Switch, DeviceTrouble> {
        app.firmware().read(|snapshot| self.shown_by(snapshot))?;

        let asked = app.firmware().query(value_of(&self.object));
        let told = timeout(self.longest, asked)
            .await
            .map_err(|_| DeviceTrouble::KlipperSilent)??;

        self.value_in(&told.status)
            .ok_or_else(|| DeviceTrouble::MissingInKlipper(self.object.to_string()))
    }

    pub async fn switch(&self, app: &App, to: Switch) -> Result<Switched, DeviceTrouble> {
        let value = match to {
            Switch::On => 1,
            Switch::Off => 0,
        };
        let script = match &self.object {
            KlipperObject::OutputPin(name) => format!("SET_PIN PIN={name} VALUE={value}"),
            KlipperObject::GcodeMacro(name) => format!("{name} VALUE={value}"),
        };

        app.firmware()
            .read(|snapshot| refuse_unless_ready(snapshot.state))?;

        match timeout(self.longest, klipper::run(app, &script)).await {
            Ok(Ok(_)) => {
                until_it_follows(
                    to,
                    Duration::ZERO,
                    app.limits().power_followed_every,
                    || self.look(app),
                )
                .await
            }

            Ok(Err(ApiError::Firmware(error))) => Err(error.into()),
            Ok(Err(_)) => Err(DeviceTrouble::KlipperNotReady),
            Err(_) => Err(DeviceTrouble::KlipperBusy { wanted: to }),
        }
    }

    fn value_in(&self, status: &StatusTree) -> Option<Switch> {
        let value = &status.raw(&self.object.to_string())?["value"];

        value
            .as_f64()
            .map(|value| value != 0.0)
            .or_else(|| value.as_bool())
            .map(Switch::from_truth)
    }
}

fn value_of(object: &KlipperObject) -> ObjectSelection {
    [(object.to_string(), Some(vec!["value".to_owned()]))].into()
}

fn refuse_unless_ready(state: KlippyState) -> Result<(), DeviceTrouble> {
    match state {
        KlippyState::Ready => Ok(()),
        KlippyState::Shutdown => Err(DeviceTrouble::KlipperShutDown),
        _ => Err(DeviceTrouble::KlipperNotReady),
    }
}
