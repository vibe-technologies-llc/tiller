use std::{convert::Infallible, time::Duration};

use tiller_firmware::FirmwareError;
use tiller_protocol::KlippyState;
use tokio::time::{Instant, timeout};

use super::{Power, klippers_state};
use crate::{ApiError, App, klipper, until::until};

const RESTART: &str = "FIRMWARE_RESTART";
const KLIPPER_LEAVES_WITHIN: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    WaitsForKlipper,
    Due(Instant),
    Sent(Instant),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Restart {
    device: String,
    delay: Duration,
    given_up_at: Instant,
    interventions: u64,
    stage: Stage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    WaitUntil(Instant),
    Send,
    Over(&'static str),
}

impl Restart {
    fn look(&mut self, klipper: KlippyState, interventions: u64, now: Instant) -> Step {
        let needs_one = matches!(klipper, KlippyState::Shutdown | KlippyState::Error);

        if let Stage::Sent(at) = self.stage {
            let lasts_until = at + KLIPPER_LEAVES_WITHIN;

            return if needs_one && now < lasts_until {
                Step::WaitUntil(lasts_until)
            } else {
                Step::Over("Klipper was restarted")
            };
        }

        if interventions != self.interventions {
            return Step::Over("somebody stepped in");
        }

        if klipper == KlippyState::Ready {
            return Step::Over("Klipper is ready without one");
        }

        if now >= self.given_up_at {
            return Step::Over("Klipper was away for too long");
        }

        if !needs_one {
            self.stage = Stage::WaitsForKlipper;
            return Step::WaitUntil(self.given_up_at);
        }

        let due = match self.stage {
            Stage::Due(at) => at,
            _ => now + self.delay,
        };

        self.stage = Stage::Due(due);

        if now >= due {
            self.stage = Stage::Sent(now);
            Step::Send
        } else {
            Step::WaitUntil(due)
        }
    }
}

impl Power {
    pub(super) fn want_a_restart(&self, device: &str, delay: Duration, patience: Duration) {
        let wish = Restart {
            device: device.to_owned(),
            delay,
            given_up_at: Instant::now() + patience,
            interventions: self.meanwhile().interventions,
            stage: Stage::WaitsForKlipper,
        };

        self.restart.send_replace(Some(wish));
    }

    pub(super) fn is_a_restart_to_come(&self) -> bool {
        self.restart.borrow().is_some()
    }

    fn look_at_the_restart(&self, klipper: KlippyState) -> Option<Step> {
        let interventions = self.meanwhile().interventions;
        let mut step = None;

        self.restart.send_if_modified(|wish| {
            step = wish
                .as_mut()
                .map(|wish| wish.look(klipper, interventions, Instant::now()));

            if let Some(Step::Over(why)) = step
                && let Some(wish) = wish.take()
            {
                tracing::info!(device = wish.device, why, "no restart of klipper is due");
                return true;
            }

            false
        });

        step
    }
}

pub async fn run(app: &App) -> Infallible {
    let power = app.power();

    let mut snapshots = app.firmware().watch();
    let mut wishes = power.restart.subscribe();
    let mut meanwhile = power.meanwhile.subscribe();

    loop {
        snapshots.mark_unchanged();
        wishes.mark_unchanged();
        meanwhile.mark_unchanged();

        let look_at = match power.look_at_the_restart(klippers_state(app)) {
            Some(Step::WaitUntil(moment)) => Some(moment),
            None | Some(Step::Over(_)) => None,

            Some(Step::Send) => {
                if let Err(error) = send(app).await {
                    tracing::warn!(%error, "klipper was not restarted after the power came on");
                }

                continue;
            }
        };

        tokio::select! {
            _ = snapshots.changed() => {}
            _ = wishes.changed() => {}
            _ = meanwhile.changed() => {}
            () = until(look_at) => {}
        }
    }
}

async fn send(app: &App) -> Result<(), ApiError> {
    let before = app.power().meanwhile().interventions;

    app.print().refuse_if_on().await?;

    if app.power().meanwhile().interventions != before {
        return Ok(());
    }

    tracing::info!("restarting klipper, since the power came on");

    match timeout(KLIPPER_LEAVES_WITHIN, klipper::run(app, RESTART)).await {
        Ok(Err(ApiError::Firmware(FirmwareError::HungUp)) | Ok(_)) | Err(_) => Ok(()),

        Ok(Err(error)) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DELAY: Duration = Duration::from_secs(1);
    const PATIENCE: Duration = Duration::from_mins(2);

    fn wanted_at(now: Instant) -> Restart {
        Restart {
            device: "printer".to_owned(),
            delay: DELAY,
            given_up_at: now + PATIENCE,
            interventions: 3,
            stage: Stage::WaitsForKlipper,
        }
    }

    #[tokio::test]
    async fn klipper_is_restarted_once_when_it_has_settled_without_its_board() {
        let now = Instant::now();
        let mut wish = wanted_at(now);
        let settled = now + Duration::from_secs(20);

        assert_eq!(
            wish.look(KlippyState::Disconnected, 3, now),
            Step::WaitUntil(now + PATIENCE)
        );
        assert_eq!(
            wish.look(KlippyState::Error, 3, settled),
            Step::WaitUntil(settled + DELAY)
        );
        assert_eq!(
            wish.look(KlippyState::Error, 3, settled + DELAY),
            Step::Send
        );
        assert!(matches!(
            wish.look(KlippyState::Error, 3, settled + DELAY),
            Step::WaitUntil(_)
        ));
        assert!(matches!(
            wish.look(KlippyState::Startup, 3, settled + DELAY),
            Step::Over(_)
        ));
    }

    #[tokio::test]
    async fn a_klipper_that_is_ready_is_left_alone() {
        let now = Instant::now();

        assert!(matches!(
            wanted_at(now).look(KlippyState::Ready, 3, now),
            Step::Over(_)
        ));
    }

    #[tokio::test]
    async fn a_stop_and_a_long_absence_call_it_off() {
        let now = Instant::now();

        assert!(matches!(
            wanted_at(now).look(KlippyState::Shutdown, 4, now),
            Step::Over(_)
        ));
        assert!(matches!(
            wanted_at(now).look(KlippyState::Disconnected, 3, now + PATIENCE),
            Step::Over(_)
        ));
        assert!(matches!(
            wanted_at(now).look(KlippyState::Error, 3, now + PATIENCE),
            Step::Over(_)
        ));
    }
}
