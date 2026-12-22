use std::{path::Path, sync::Arc};

use tiller_config::{Config, ConfigFile};
use tiller_klippy::Klippy;
use tiller_protocol::Notification;

use crate::{
    Access, Connections, Limits, PrintWatch, ServerError, StoreWork, access::Purpose, components,
    files::FileWork, registry::Registry, store,
};

const DEFAULT_KLIPPY_SOCKET: &str = "/tmp/klippy_uds";

#[derive(Clone)]
pub struct App(Arc<Shared>);

struct Shared {
    file: ConfigFile,
    limits: Limits,
    registry: Registry,
    access: Access,
    connections: Arc<Connections>,
    files: FileWork,
    store: StoreWork,
    klippy: Klippy,
    print: Arc<PrintWatch>,
}

impl App {
    pub fn new(file: impl Into<ConfigFile>) -> Result<Self, ServerError> {
        Self::assemble(file, Registry::default(), Limits::default())
    }

    pub fn assemble(
        file: impl Into<ConfigFile>,
        mut registry: Registry,
        limits: Limits,
    ) -> Result<Self, ServerError> {
        components::register(&mut registry)?;

        let file = file.into();
        let store = store::open(&file.config.files, limits.store)?;

        let access = Access::open(file.config.access.clone(), &store, &limits)?;
        let socket = file.config.klippy.socket.as_deref();
        let klippy = Klippy::start(socket.unwrap_or(Path::new(DEFAULT_KLIPPY_SOCKET)));

        let print = Arc::new(PrintWatch::new(klippy.clone()));

        Ok(Self(Arc::new(Shared {
            klippy,
            files: FileWork::new(&file.config.files, limits.long_file_work, print.clone()),
            print,
            store: StoreWork::new(store, limits.store_readers),
            file,
            registry,
            access,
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

    pub fn store(&self) -> &StoreWork {
        &self.0.store
    }

    pub fn klippy(&self) -> &Klippy {
        &self.0.klippy
    }

    pub fn print(&self) -> &PrintWatch {
        &self.0.print
    }

    pub fn notify(&self, notification: &Notification) {
        self.connections().notify(notification, |visitor| {
            self.access().admit(visitor, Purpose::Listen).is_ok()
        });
    }
}
