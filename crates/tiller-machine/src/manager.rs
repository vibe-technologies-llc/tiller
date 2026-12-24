use std::{convert::Infallible, pin::Pin};

use tiller_protocol::calls::machine::ServiceState;

use crate::{AllowedServices, MachineError, PowerAction, Service, ServiceAction};

pub type Answer<'a, T> = Pin<Box<dyn Future<Output = Result<T, MachineError>> + Send + 'a>>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unit {
    pub name: String,
    pub state: ServiceState,
}

pub trait ServiceManager: Send + Sync {
    fn loaded<'a>(&'a self, allowed: &'a AllowedServices) -> Answer<'a, Vec<Unit>>;

    fn follow<'a>(
        &'a self,
        allowed: &'a AllowedServices,
        tell: &'a (dyn Fn(Unit) + Send + Sync),
    ) -> Answer<'a, Infallible>;

    fn last_run<'a>(&'a self, service: &'a Service) -> Answer<'a, String>;

    fn act<'a>(&'a self, action: ServiceAction, service: &'a Service) -> Answer<'a, ()>;

    fn power(&self, action: PowerAction) -> Answer<'_, ()>;

    fn may_power(&self) -> Answer<'_, bool>;

    fn virtualization(&self) -> Answer<'_, String>;
}

pub struct NoServiceManager;

fn nobody<'a, T: Send + 'a>() -> Answer<'a, T> {
    Box::pin(async { Err(MachineError::NoServiceManager) })
}

impl ServiceManager for NoServiceManager {
    fn loaded<'a>(&'a self, _allowed: &'a AllowedServices) -> Answer<'a, Vec<Unit>> {
        nobody()
    }

    fn follow<'a>(
        &'a self,
        _allowed: &'a AllowedServices,
        _tell: &'a (dyn Fn(Unit) + Send + Sync),
    ) -> Answer<'a, Infallible> {
        nobody()
    }

    fn last_run<'a>(&'a self, _service: &'a Service) -> Answer<'a, String> {
        nobody()
    }

    fn act<'a>(&'a self, _action: ServiceAction, _service: &'a Service) -> Answer<'a, ()> {
        nobody()
    }

    fn power(&self, _action: PowerAction) -> Answer<'_, ()> {
        nobody()
    }

    fn may_power(&self) -> Answer<'_, bool> {
        nobody()
    }

    fn virtualization(&self) -> Answer<'_, String> {
        nobody()
    }
}
