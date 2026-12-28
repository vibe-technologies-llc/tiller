use std::{convert::Infallible, fs, future::pending, path::Path};

use parking_lot::Mutex;
use tiller_firmware::Snapshot;
use tiller_macros::{MissingSection, what_a_print_lacks};
use tiller_protocol::KlippyState;

use crate::{
    App,
    files::{GCODES, Pace},
    klippers_config,
};

const VIRTUAL_SDCARD: &str = "virtual_sdcard";
const PATH: &str = "path";
const WHERE_IT_IS_ADDED: &str = "Set up Klipper, on the Machine page of tiller's website and desktop app, adds it to printer.cfg.";

#[derive(Debug, Default)]
pub struct PrinterCfg {
    prints_from_elsewhere: Mutex<Option<String>>,
}

pub struct Lacked {
    pub requirements: Vec<String>,
    pub warnings: Vec<String>,
}

pub fn missing_in(snapshot: &Snapshot) -> Vec<MissingSection> {
    if has_said_what_it_has(snapshot) {
        what_a_print_lacks(|name| snapshot.objects.iter().any(|object| object == name))
    } else {
        Vec::new()
    }
}

pub fn lacked(app: &App, missing: Vec<MissingSection>) -> Lacked {
    let requirements = missing
        .iter()
        .map(|section| section.name.to_owned())
        .collect();
    let mut warnings = missing
        .into_iter()
        .map(|mut section| {
            section.warning.push(' ');
            section.warning.push_str(WHERE_IT_IS_ADDED);
            section.warning
        })
        .collect::<Vec<_>>();

    warnings.extend(app.printer_cfg().prints_from_elsewhere.lock().clone());

    Lacked {
        requirements,
        warnings,
    }
}

pub async fn follow(app: &App) -> Infallible {
    let mut snapshots = app.firmware().watch();

    loop {
        if snapshots.wait_for(has_said_what_it_has).await.is_err() {
            pending::<()>().await;
        }

        let elsewhere = prints_from_elsewhere(app).await;

        *app.printer_cfg().prints_from_elsewhere.lock() = elsewhere;

        if snapshots
            .wait_for(|snapshot| !has_said_what_it_has(snapshot))
            .await
            .is_err()
        {
            pending::<()>().await;
        }

        *app.printer_cfg().prints_from_elsewhere.lock() = None;
    }
}

fn has_said_what_it_has(snapshot: &Snapshot) -> bool {
    snapshot.state == KlippyState::Ready && !snapshot.objects.is_empty()
}

async fn prints_from_elsewhere(app: &App) -> Option<String> {
    let loaded = klippers_config::loaded(app, app.limits().klipper_tells_its_configuration).await?;
    let written = loaded.option(VIRTUAL_SDCARD, PATH)?.trim().to_owned();

    let theirs = match written.strip_prefix("~/") {
        Some(below_home) => app.host().home()?.join(below_home),
        None => written.clone().into(),
    };

    if !theirs.is_absolute() {
        return None;
    }

    app.files()
        .run(Pace::Quick, move |files| {
            let ours = files.root(GCODES)?;

            Ok((!is_one_folder(&theirs, ours.folder())).then(|| {
                format!(
                    "Klipper prints out of {written} ([virtual_sdcard] in printer.cfg), but the \
                     files are kept in {}: nothing uploaded here can be printed. Make that the \
                     `path` of [virtual_sdcard] and restart Klipper.",
                    ours.folder().display()
                )
            }))
        })
        .await
        .ok()
        .flatten()
}

fn is_one_folder(theirs: &Path, ours: &Path) -> bool {
    theirs == ours
        || fs::canonicalize(theirs)
            .is_ok_and(|theirs| fs::canonicalize(ours).is_ok_and(|ours| theirs == ours))
}
