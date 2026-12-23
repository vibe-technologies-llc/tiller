use gpui::{App, AppContext as _};
use oo7::{Keyring, dbus::Error as ServiceProblem};
use tiller_link::Address;

use super::{Errand, Vault, label};
use crate::error::DesktopError;

pub struct System;

type Attributes = [(&'static str, String); 2];

impl Vault for System {
    fn entry(&self, _: &Address, name: &str) -> String {
        label(name)
    }

    fn read(&self, address: &Address, cx: &App) -> Errand<Option<String>> {
        let attributes = attributes(address);

        cx.background_spawn(async move {
            let keyring = unlocked().await?;
            let found = keyring.search_items(&attributes).await?;

            let Some(item) = found.first() else {
                return Ok(None);
            };

            item.unlock().await?;

            let secret = item.secret().await?;

            String::from_utf8(secret.to_vec())
                .map(Some)
                .map_err(|_| DesktopError::KeyNotUnderstood)
        })
    }

    fn write(&self, address: &Address, name: &str, secret: String, cx: &App) -> Errand<()> {
        let (attributes, label) = (attributes(address), label(name));

        cx.background_spawn(async move {
            let replaces = true;

            unlocked()
                .await?
                .create_item(&label, &attributes, secret, replaces)
                .await?;
            Ok(())
        })
    }

    fn rename(&self, address: &Address, name: &str, cx: &App) -> Errand<()> {
        let (attributes, label) = (attributes(address), label(name));

        cx.background_spawn(async move {
            let keyring = Keyring::host().await?;

            if keyring.is_locked().await? {
                return Ok(());
            }

            for item in keyring.search_items(&attributes).await? {
                item.set_label(&label).await?;
            }

            Ok(())
        })
    }

    fn forget(&self, address: &Address, cx: &App) -> Errand<()> {
        let attributes = attributes(address);

        cx.background_spawn(async move {
            unlocked().await?.delete(&attributes).await?;
            Ok(())
        })
    }
}

fn attributes(address: &Address) -> Attributes {
    [
        ("application", "tiller".to_owned()),
        ("address", address.to_string()),
    ]
}

async fn unlocked() -> Result<Keyring, oo7::Error> {
    let keyring = Keyring::host().await?;

    keyring.unlock().await?;
    Ok(keyring)
}

impl From<oo7::Error> for DesktopError {
    fn from(problem: oo7::Error) -> Self {
        match problem {
            oo7::Error::DBus(ServiceProblem::Dismissed) => Self::SecretStoreStayedLocked,
            problem => Self::SecretStoreFailed(Box::new(problem)),
        }
    }
}
