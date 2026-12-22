mod server;

use crate::{Registry, RegistryError};

type Registration = fn(&mut Registry) -> Result<(), RegistryError>;

const REGISTRATIONS: [Registration; 1] = [server::register];

pub fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    REGISTRATIONS
        .into_iter()
        .try_for_each(|register| register(registry))
}
