use std::error::Error as StdError;

use gpui::{App, AppContext as _, Task};

use super::{Entry, Errand, Vault};
use crate::error::DesktopError;

pub struct System;

impl Vault for System {
    fn named(&self, entry: &Entry, _: &str) -> String {
        place(entry)
    }

    fn read(&self, entry: &Entry, cx: &App) -> Errand<Option<String>> {
        let reading = cx.read_credentials(&place(entry));

        cx.background_spawn(async move {
            reading
                .await
                .map_err(refused)?
                .map(|(_, secret)| String::from_utf8(secret))
                .transpose()
                .map_err(|_| DesktopError::KeyNotUnderstood)
        })
    }

    fn write(&self, entry: &Entry, name: &str, secret: String, cx: &App) -> Errand<()> {
        finished(
            cx.write_credentials(&place(entry), name, secret.as_bytes()),
            cx,
        )
    }

    fn rename(&self, _: &Entry, _: &str, _: &App) -> Errand<()> {
        Task::ready(Ok(()))
    }

    fn forget(&self, entry: &Entry, cx: &App) -> Errand<()> {
        finished(cx.delete_credentials(&place(entry)), cx)
    }
}

fn place(entry: &Entry) -> String {
    entry.label(&entry.address.to_string())
}

fn finished(errand: Task<gpui::Result<()>>, cx: &App) -> Errand<()> {
    cx.background_spawn(async move { errand.await.map_err(refused) })
}

fn refused(problem: impl Into<Box<dyn StdError + Send + Sync>>) -> DesktopError {
    DesktopError::SecretStoreFailed(problem.into())
}
