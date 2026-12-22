use std::sync::Arc;

use tiller_config::{Config, ConfigFile};
use tiller_protocol::Notification;

use crate::{
    Access, Connections, Limits, RegistryError, access::Purpose, components, files::FileWork,
    registry::Registry,
};

#[derive(Clone)]
pub struct App(Arc<Shared>);

struct Shared {
    file: ConfigFile,
    limits: Limits,
    registry: Registry,
    access: Access,
    connections: Arc<Connections>,
    files: FileWork,
}

impl App {
    pub fn new(file: impl Into<ConfigFile>) -> Result<Self, RegistryError> {
        Self::assemble(file, Registry::default(), Limits::default())
    }

    pub fn assemble(
        file: impl Into<ConfigFile>,
        mut registry: Registry,
        limits: Limits,
    ) -> Result<Self, RegistryError> {
        components::register(&mut registry)?;

        let file = file.into();

        Ok(Self(Arc::new(Shared {
            files: FileWork::new(&file.config.files, limits.long_file_work),
            file,
            registry,
            access: Access::default(),
            connections: Arc::new(Connections::new(limits.clone())),
            limits,
        })))
    }

    pub fn config(&self) -> &Config {
        &self.0.file.config
    }

    pub fn config_file(&self) -> &ConfigFile {
        &self.0.file
    }

    pub fn limits(&self) -> &Limits {
        &self.0.limits
    }

    pub fn registry(&self) -> &Registry {
        &self.0.registry
    }

    pub fn access(&self) -> &Access {
        &self.0.access
    }

    pub fn connections(&self) -> &Arc<Connections> {
        &self.0.connections
    }

    pub fn files(&self) -> &FileWork {
        &self.0.files
    }

    pub fn notify(&self, notification: &Notification) {
        self.connections().notify(notification, |visitor| {
            self.access().admit(visitor, Purpose::Listen).is_ok()
        });
    }
}
