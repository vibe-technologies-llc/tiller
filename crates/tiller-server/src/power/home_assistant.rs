use std::time::Duration;

use hyper::Method;
use serde_json::{Value, json};
use tiller_config::HomeAssistantSection;

use super::{
    DeviceTrouble, Switch, Switched,
    over_http::{Heard, Question, Wire, origin_of},
    until_it_follows,
};
use crate::way_out::Origin;

#[derive(Debug)]
pub struct HomeAssistant {
    wire: Wire,
    origin: Origin,
    section: HomeAssistantSection,
}

impl HomeAssistant {
    pub fn new(wire: Wire, section: HomeAssistantSection) -> Self {
        Self {
            origin: origin_of(&section.address, section.is_encrypted),
            wire,
            section,
        }
    }

    pub async fn look(&self) -> Result<Switch, DeviceTrouble> {
        let path = format!("/api/states/{}", self.section.entity);

        let told = self.put(Method::GET, &path, None).await?.json()?;
        let state = told["state"].as_str().ok_or(DeviceTrouble::Unreadable)?;

        Switch::read(state).ok_or(DeviceTrouble::UnknownToHomeAssistant)
    }

    pub async fn switch(&self, to: Switch, every: Duration) -> Result<Switched, DeviceTrouble> {
        let path = format!("/api/services/{}/turn_{to}", self.section.domain);
        let body = json!({"entity_id": self.section.entity});

        self.put(Method::POST, &path, Some(body)).await?.agreed()?;

        until_it_follows(to, self.section.status_delay, every, || self.look()).await
    }

    async fn put(
        &self,
        method: Method,
        path: &str,
        json: Option<Value>,
    ) -> Result<Heard, DeviceTrouble> {
        self.wire
            .put(
                &self.origin,
                Question {
                    method,
                    path,
                    authorization: Some(format!("Bearer {}", self.section.token.reveal())),
                    json,
                },
            )
            .await
    }
}
