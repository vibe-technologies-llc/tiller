use std::error::Error as StdError;

use gpui::{App, AppContext as _, Task};
use tiller_link::Address;

use super::{Errand, Vault, label};
use crate::error::DesktopError;

pub struct System;

impl Vault for System {
    fn entry(&self, address: &Address, _: &str) -> String {
        entry(address)
    }

    fn read(&self, address: &Address, cx: &App) -> Errand<Option<String>> {
        let reading = cx.read_credentials(&entry(address));

        cx.background_spawn(async move {
            reading
                .await
                .map_err(refused)?
                .map(|(_, secret)| String::from_utf8(secret))
                .transpose()
                .map_err(|_| DesktopError::KeyNotUnderstood)
        })
    }

    fn write(&self, address: &Address, name: &str, secret: String, cx: &App) -> Errand<()> {
        finished(
            cx.write_credentials(&entry(address), name, secret.as_bytes()),
            cx,
        )
    }

    fn rename(&self, _: &Address, _: &str, _: &App) -> Errand<()> {
        Task::ready(Ok(()))
    }

    fn forget(&self, address: &Address, cx: &App) -> Errand<()> {
        finished(cx.delete_credentials(&entry(address)), cx)
    }
}

fn entry(address: &Address) -> String {
    label(&address.to_string())
}

fn finished(errand: Task<gpui::Result<()>>, cx: &App) -> Errand<()> {
    cx.background_spawn(async move { errand.await.map_err(refused) })
}

fn refused(problem: impl Into<Box<dyn StdError + Send + Sync>>) -> DesktopError {
    DesktopError::SecretStoreFailed(problem.into())
}
