use std::{fmt::Write as _, time::Duration};

use hyper::{StatusCode, header::WWW_AUTHENTICATE};
use parking_lot::Mutex;
use serde_json::Value;
use tiller_config::{Login, ShellySection};

use super::{
    DeviceTrouble, Switch, Switched,
    digest::{Challenge, Proof},
    over_http::{Heard, Question, Wire, basic, origin_of},
};
use crate::way_out::Origin;

const USER_OF_LATER_GENERATIONS: &str = "admin";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Generation {
    First,
    Later,
}

#[derive(Debug)]
pub struct Shelly {
    wire: Wire,
    origin: Origin,
    section: ShellySection,
    generation: Mutex<Option<Generation>>,
}

impl Shelly {
    pub fn new(wire: Wire, section: ShellySection) -> Self {
        Self {
            origin: origin_of(&section.address, section.is_encrypted),
            wire,
            section,
            generation: Mutex::default(),
        }
    }

    pub async fn look(&self) -> Result<Switch, DeviceTrouble> {
        let output = self.section.output;

        self.forgetting_a_wrong_generation(async {
            match self.generation().await? {
                Generation::First => state_in(&self.first(&format!("/relay/{output}")).await?),

                Generation::Later => {
                    let path = format!("/rpc/Switch.GetStatus?id={output}");

                    state_in(&self.later(&path).await?)
                }
            }
        })
        .await
    }

    pub async fn switch(&self, to: Switch) -> Result<Switched, DeviceTrouble> {
        let output = self.section.output;
        let off_later = self.section.off_seconds_later.filter(|_| to == Switch::Off);
        let turned = if off_later.is_some() { Switch::On } else { to };

        self.forgetting_a_wrong_generation(async {
            match self.generation().await? {
                Generation::First => {
                    let mut path = format!("/relay/{output}?turn={turned}");

                    if let Some(seconds) = off_later {
                        let _ = write!(path, "&timer={seconds}");
                    }

                    if state_in(&self.first(&path).await?)? != turned {
                        return Err(DeviceTrouble::DidNotFollow(to));
                    }
                }

                Generation::Later => {
                    let is_on = turned == Switch::On;
                    let mut path = format!("/rpc/Switch.Set?id={output}&on={is_on}");

                    if let Some(seconds) = off_later {
                        let _ = write!(path, "&toggle_after={seconds}");
                    }

                    self.later(&path).await?;

                    let status = format!("/rpc/Switch.GetStatus?id={output}");

                    if state_in(&self.later(&status).await?)? != turned {
                        return Err(DeviceTrouble::DidNotFollow(to));
                    }
                }
            }

            Ok(off_later.map_or(Switched::Now, |seconds| {
                Switched::OffIn(Duration::from_secs(seconds.into()))
            }))
        })
        .await
    }

    async fn forgetting_a_wrong_generation<T>(
        &self,
        work: impl Future<Output = Result<T, DeviceTrouble>>,
    ) -> Result<T, DeviceTrouble> {
        work.await.inspect_err(|_| *self.generation.lock() = None)
    }

    async fn generation(&self) -> Result<Generation, DeviceTrouble> {
        let known = *self.generation.lock();

        if let Some(known) = known {
            return Ok(known);
        }

        let about = self
            .wire
            .put(&self.origin, Question::get("/shelly"))
            .await?
            .json()?;
        let found = if about["gen"].as_u64().is_some_and(|number| number >= 2) {
            Generation::Later
        } else {
            Generation::First
        };

        *self.generation.lock() = Some(found);

        Ok(found)
    }

    async fn first(&self, path: &str) -> Result<Value, DeviceTrouble> {
        self.wire
            .put(
                &self.origin,
                Question {
                    authorization: self.section.login.as_ref().map(basic),
                    ..Question::get(path)
                },
            )
            .await?
            .json()
    }

    async fn later(&self, path: &str) -> Result<Value, DeviceTrouble> {
        let heard = self.wire.put(&self.origin, Question::get(path)).await?;

        let proved = match &self.section.login {
            Some(login) if heard.status == StatusCode::UNAUTHORIZED => {
                prove(login, &heard, path).ok_or(DeviceTrouble::LoginRefused)?
            }

            _ => return heard.json(),
        };

        self.wire
            .put(
                &self.origin,
                Question {
                    authorization: Some(proved),
                    ..Question::get(path)
                },
            )
            .await?
            .json()
    }
}

fn prove(login: &Login, heard: &Heard, uri: &str) -> Option<String> {
    let challenge = Challenge::read(heard.headers.get(WWW_AUTHENTICATE)?.to_str().ok()?)?;
    let salt = getrandom::u64().ok()?;

    Some(challenge.answer(&Proof {
        user: USER_OF_LATER_GENERATIONS,
        password: login.password.reveal(),
        method: "GET",
        uri,
        salt: &format!("{salt:016x}"),
    }))
}

fn state_in(answer: &Value) -> Result<Switch, DeviceTrouble> {
    answer["ison"]
        .as_bool()
        .or_else(|| answer["output"].as_bool())
        .map(Switch::from_truth)
        .ok_or(DeviceTrouble::Unreadable)
}
