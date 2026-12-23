#[cfg(test)]
pub mod pretend;
#[cfg_attr(target_os = "linux", path = "vault/secret_service.rs")]
#[cfg_attr(not(target_os = "linux"), path = "vault/keychain.rs")]
mod system;

use std::rc::Rc;

use gpui::{App, Task};
use tiller_link::Address;

use crate::error::DesktopError;

pub type Errand<T> = Task<Result<T, DesktopError>>;

pub trait Vault {
    fn entry(&self, address: &Address, name: &str) -> String;

    fn read(&self, address: &Address, cx: &App) -> Errand<Option<String>>;

    fn write(&self, address: &Address, name: &str, secret: String, cx: &App) -> Errand<()>;

    fn rename(&self, address: &Address, name: &str, cx: &App) -> Errand<()>;

    fn forget(&self, address: &Address, cx: &App) -> Errand<()>;
}

pub fn of_this_system() -> Rc<dyn Vault> {
    Rc::new(system::System)
}

fn label(name: &str) -> String {
    format!("tiller: {name}")
}
