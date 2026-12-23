use gpui::{App, AppContext as _};
use oo7::{Keyring, dbus::Error as ServiceProblem};

use super::{Entry, Errand, Vault};
use crate::error::DesktopError;

pub struct System;

type Attributes = [(&'static str, String); 2];

impl Vault for System {
    fn named(&self, entry: &Entry, name: &str) -> String {
        entry.label(name)
    }

    fn read(&self, entry: &Entry, cx: &App) -> Errand<Option<String>> {
        let attributes = attributes(entry);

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

    fn write(&self, entry: &Entry, name: &str, secret: String, cx: &App) -> Errand<()> {
        let (attributes, label) = (attributes(entry), entry.label(name));

        cx.background_spawn(async move {
            let replaces = true;

            unlocked()
                .await?
                .create_item(&label, &attributes, secret, replaces)
                .await?;
            Ok(())
        })
    }

    fn rename(&self, entry: &Entry, name: &str, cx: &App) -> Errand<()> {
        let (attributes, label) = (attributes(entry), entry.label(name));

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

    fn forget(&self, entry: &Entry, cx: &App) -> Errand<()> {
        let attributes = attributes(entry);

        cx.background_spawn(async move {
            unlocked().await?.delete(&attributes).await?;
            Ok(())
        })
    }
}

fn attributes(entry: &Entry) -> Attributes {
    [
        ("application", "tiller".to_owned()),
        ("address", entry.place()),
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
