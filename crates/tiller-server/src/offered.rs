use std::future::pending;

use serde_json::{Map, Value};
use tiller_firmware::{FirmwareError, RemoteMethod};

use crate::App;

pub struct OfferedToMacros(Option<RemoteMethod>);

impl OfferedToMacros {
    pub fn named(app: &App, name: &str) -> Self {
        let method = app
            .firmware()
            .register_remote_method(name)
            .inspect_err(|error| tracing::error!(%error, "macros cannot call it"))
            .ok();

        Self(method)
    }

    pub async fn is_called(&mut self) {
        let _arguments = self.is_called_with().await;
    }

    pub async fn is_called_with(&mut self) -> Map<String, Value> {
        let Some(method) = &mut self.0 else {
            return pending().await;
        };

        match method.next().await {
            Ok(arguments) => arguments,
            Err(FirmwareError::Missed { .. }) => Map::new(),
            Err(_) => pending().await,
        }
    }
}
