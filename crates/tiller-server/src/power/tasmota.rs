use std::time::Duration;

use form_urlencoded::Serializer;
use serde_json::Value;
use tiller_config::TasmotaSection;

use super::{
    DeviceTrouble, Switch, Switched,
    over_http::{Question, Wire, origin_of},
};
use crate::way_out::Origin;

const FORGETS_WHAT_IT_HAS_YET_TO_DO: &str = "Backlog";
const NOT_LOGGED_IN: &str = "WARNING";

#[derive(Debug)]
pub struct Tasmota {
    wire: Wire,
    origin: Origin,
    section: TasmotaSection,
}

impl Tasmota {
    pub fn new(wire: Wire, section: TasmotaSection) -> Self {
        Self {
            origin: origin_of(&section.address, section.is_encrypted),
            wire,
            section,
        }
    }

    pub async fn look(&self) -> Result<Switch, DeviceTrouble> {
        let answer = self.run(&self.power()).await?;

        self.state_in(&answer)
    }

    pub async fn switch(&self, to: Switch) -> Result<Switched, DeviceTrouble> {
        let command = format!("{} {to}", self.power());

        match (to, self.section.off_seconds_later) {
            (Switch::Off, Some(seconds)) => {
                let tenths = u64::from(seconds) * 10;

                self.run(&format!("Backlog Delay {tenths}; {command}"))
                    .await?;

                Ok(Switched::OffIn(Duration::from_secs(seconds.into())))
            }

            (_, is_delayed) => {
                if is_delayed.is_some() {
                    self.run(FORGETS_WHAT_IT_HAS_YET_TO_DO).await?;
                }

                let answer = self.run(&command).await?;

                if self.state_in(&answer)? == to {
                    Ok(Switched::Now)
                } else {
                    Err(DeviceTrouble::DidNotFollow(to))
                }
            }
        }
    }

    fn power(&self) -> String {
        format!("Power{}", self.section.output)
    }

    fn state_in(&self, answer: &Value) -> Result<Switch, DeviceTrouble> {
        let only_output = (self.section.output <= 1).then_some("POWER");

        [Some(self.power().to_uppercase().as_str()), only_output]
            .into_iter()
            .flatten()
            .find_map(|name| answer[name].as_str())
            .and_then(Switch::read)
            .ok_or(DeviceTrouble::Unreadable)
    }

    fn path_of(&self, command: &str) -> String {
        let mut query = Serializer::new(String::new());

        if let Some(login) = &self.section.login {
            query
                .append_pair("user", &login.user)
                .append_pair("password", login.password.reveal());
        }

        let query = query.append_pair("cmnd", command).finish();

        format!("/cm?{}", query.replace('+', "%20"))
    }

    async fn run(&self, command: &str) -> Result<Value, DeviceTrouble> {
        let path = self.path_of(command);
        let answer = self
            .wire
            .put(&self.origin, Question::get(&path))
            .await?
            .json()?;

        if answer.get(NOT_LOGGED_IN).is_some() {
            Err(DeviceTrouble::LoginRefused)
        } else {
            Ok(answer)
        }
    }
}
