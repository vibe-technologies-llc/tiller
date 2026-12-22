use std::sync::Arc;

use serde_json::Value;
use tiller_config::Config;

use crate::{ApiError, RegistryError, components, registry::Registry};

#[derive(Clone)]
pub struct App(Arc<Shared>);

struct Shared {
    config: Config,
    registry: Registry,
}

impl App {
    pub fn new(config: Config) -> Result<Self, RegistryError> {
        let mut registry = Registry::default();

        components::register(&mut registry)?;

        Ok(Self(Arc::new(Shared { config, registry })))
    }

    pub fn config(&self) -> &Config {
        &self.0.config
    }

    pub fn registry(&self) -> &Registry {
        &self.0.registry
    }

    pub async fn call(&self, method: &str, params: Value) -> Result<Value, ApiError> {
        self.registry().call(self.clone(), method, params).await
    }
}
