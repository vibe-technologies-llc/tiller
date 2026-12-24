#[cfg(test)]
pub mod pretend;
#[cfg_attr(target_os = "linux", path = "vault/secret_service.rs")]
#[cfg_attr(not(target_os = "linux"), path = "vault/keychain.rs")]
mod system;

use std::rc::Rc;

use gpui::{App, Task};
use tiller_link::Address;

use crate::error::{DesktopError, tell};

pub type Errand<T> = Task<Result<T, DesktopError>>;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Kind {
    Key,
    Pass,
}

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct Entry {
    pub address: Address,
    pub kind: Kind,
}

pub trait Vault {
    fn named(&self, entry: &Entry, name: &str) -> String;

    fn read(&self, entry: &Entry, cx: &App) -> Errand<Option<String>>;

    fn write(&self, entry: &Entry, name: &str, secret: String, cx: &App) -> Errand<()>;

    fn rename(&self, entry: &Entry, name: &str, cx: &App) -> Errand<()>;

    fn forget(&self, entry: &Entry, cx: &App) -> Errand<()>;
}

impl Entry {
    pub fn key_of(address: &Address) -> Self {
        Self {
            address: address.clone(),
            kind: Kind::Key,
        }
    }

    pub fn pass_of(address: &Address) -> Self {
        Self {
            address: address.clone(),
            kind: Kind::Pass,
        }
    }

    #[cfg(any(test, target_os = "linux"))]
    fn place(&self) -> String {
        self.labelled(&self.address.to_string())
    }

    fn label(&self, name: &str) -> String {
        format!("tiller: {}", self.labelled(name))
    }

    fn labelled(&self, name: &str) -> String {
        match self.kind {
            Kind::Key => name.to_owned(),
            Kind::Pass => format!("{name} (Cloudflare)"),
        }
    }
}

pub fn carry(vault: Rc<dyn Vault>, from: Entry, to: Entry, name: String, cx: &App) -> Errand<bool> {
    cx.spawn(async move |cx| {
        let Some(secret) = cx.update(|cx| vault.read(&from, cx)).await? else {
            return Ok(false);
        };

        cx.update(|cx| vault.write(&to, &name, secret, cx)).await?;

        if let Err(problem) = cx.update(|cx| vault.forget(&from, cx)).await {
            tell(&problem);
        }

        Ok(true)
    })
}

pub fn of_this_system() -> Rc<dyn Vault> {
    Rc::new(system::System)
}
