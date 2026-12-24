use std::{collections::BTreeMap, convert::Infallible, future::pending, sync::Arc};

use serde_json::{Map, Value};
use tiller_files::{FilesError, ListedFile, RelativePath, is_readable_gcode};
use tiller_gcode::check::VERSION;
use tiller_klippy::KlippyError;
use tiller_protocol::{
    KlippyState, Notification,
    calls::checks::{CheckFile, CheckStanding, FileCheck, FileChecked, GcodeReport},
    objects::CONFIGFILE,
};
use tiller_store::GcodeCheck;
use tokio::time::sleep;

use super::metadata::{Reading, gcode_at};
use crate::{
    ApiError, App, Context, apart,
    api_error::in_full,
    checks::{KnownPrinter, Outcome, PrinterAsTold},
    files::{GCODES, Pace},
    gcodes::record::Record,
    print::{until_a_print_begins, until_nothing_prints},
    turns::Urgency,
};

const SETTINGS: &str = "settings";
const GCODE: &str = "gcode";
const COMMANDS: &str = "commands";
const HELP: &str = "gcode/help";

pub async fn run(app: &App) -> Infallible {
    if app.host().own_program().is_none() {
        pending::<()>().await;
    }

    tokio::select! {
        never = get_to_know_the_printer(app) => never,
        never = want_the_newest(app) => never,
        never = check_one_after_another(app) => never,
    }
}

pub async fn check(context: Context, asked: CheckFile) -> Result<FileCheck, ApiError> {
    let app = &context.app;
    let path = RelativePath::parse(&asked.filename)?;

    if !is_readable_gcode(&path) {
        return Err(ApiError::NotGcode(asked.filename));
    }

    let wanted = path.clone();
    let version = app
        .files()
        .run(Pace::Quick, move |files| files.gcode_version(&wanted))
        .await?;

    if version.is_none() {
        return Err(FilesError::Missing(asked.filename).into());
    }

    let standing = |standing| FileCheck {
        filename: path.to_string(),
        standing,
        ..FileCheck::default()
    };

    if app.host().own_program().is_none() {
        return Ok(FileCheck {
            reason: Some(in_full(&apart::ApartError::NoProgram)),
            ..standing(CheckStanding::Failed)
        });
    }

    let printer = app.checks().printer();

    if let Some(printer) = &printer
        && let Some((_, Some(outcome))) = look_up(app, &path, printer).await?
    {
        return Ok(match outcome {
            Outcome::Found(report) => FileCheck {
                report: Some(*report),
                ..standing(CheckStanding::Checked)
            },

            Outcome::Failed(reason) => FileCheck {
                reason: Some(reason),
                ..standing(CheckStanding::Failed)
            },
        });
    }

    if app.checks().is_in_hand(&path) {
        return Ok(standing(CheckStanding::Running));
    }

    app.checks().want(path.clone());

    Ok(standing(if app.print().current().is_some() {
        CheckStanding::AfterThePrint
    } else if printer.is_none() {
        CheckStanding::WithoutKlipper
    } else {
        CheckStanding::InLine
    }))
}

async fn get_to_know_the_printer(app: &App) -> Infallible {
    let mut snapshots = app.klippy().watch();
    let is_ready = |state: KlippyState| state == KlippyState::Ready;

    loop {
        if snapshots
            .wait_for(|snapshot| is_ready(snapshot.state))
            .await
            .is_err()
        {
            pending::<()>().await;
        }

        match ask_klipper(app).await.map(KnownPrinter::new) {
            Ok(Ok(printer)) => app.checks().meet(printer),
            Ok(Err(error)) => tracing::warn!(%error, "the printer's limits cannot be written down"),

            Err(error) => {
                tracing::debug!(%error, "klipper did not tell its configuration");
                sleep(app.limits().look_for_klipper_every).await;
                continue;
            }
        }

        let _it_never_ends_before_us = snapshots
            .wait_for(|snapshot| !is_ready(snapshot.state))
            .await;
    }
}

async fn ask_klipper(app: &App) -> Result<PrinterAsTold, KlippyError> {
    let only = |field: &str| Some(vec![field.to_owned()]);
    let asked = BTreeMap::from([
        (CONFIGFILE.to_owned(), only(SETTINGS)),
        (GCODE.to_owned(), only(COMMANDS)),
    ]);

    let told = app.klippy().query(asked).await?.status;
    let field = |object: &str, field: &str| told.raw(object).and_then(|told| told.get(field));
    let names = |of: &Value| {
        of.as_object()
            .map(|named| named.keys().cloned().collect::<Vec<_>>())
            .filter(|names| !names.is_empty())
    };

    let settings = field(CONFIGFILE, SETTINGS).cloned().unwrap_or_default();
    let every_instruction = field(GCODE, COMMANDS).and_then(names);

    if let Some(instructions) = every_instruction {
        return Ok(PrinterAsTold {
            settings,
            instructions,
            has_every_instruction: true,
        });
    }

    let help = app.klippy().call(HELP, &Map::new()).await?;

    Ok(PrinterAsTold {
        settings,
        instructions: names(&help).unwrap_or_default(),
        has_every_instruction: false,
    })
}

async fn want_the_newest(app: &App) -> Infallible {
    loop {
        app.checks().asked_to_look_over().await;
        app.gcodes().until_looked_over().await;

        let listed = app
            .files()
            .run(Pace::Quick, |files| files.list_root(GCODES))
            .await;

        match listed {
            Ok(files) => app.checks().want_unasked(newest_first(files)),
            Err(error) => tracing::warn!(%error, "the newest files are not checked"),
        }
    }
}

fn newest_first(mut files: Vec<ListedFile>) -> Vec<RelativePath> {
    files.retain(|file| is_readable_gcode(&file.path) && file.info.size > 0);
    files.sort_by(|one, other| other.info.modified.total_cmp(&one.info.modified));

    files.into_iter().map(|file| file.path).collect()
}

async fn check_one_after_another(app: &App) -> Infallible {
    let checks = app.checks();
    let mut printers = checks.watch_the_printer();

    loop {
        checks.until_one_is_wanted().await;

        drop(printers.wait_for(Option::is_some).await);

        until_nothing_prints(app).await;
        printers.mark_unchanged();

        let Some((printer, in_hand)) = checks.printer().zip(checks.next()) else {
            continue;
        };

        let done = tokio::select! {
            biased;
            () = until_a_print_begins(app) => None,
            _ = printers.changed() => None,
            done = check_and_keep(app, &in_hand.file, &printer) => Some(done),
        };

        match done {
            None => in_hand.put_back(),
            Some(Ok(())) => {}

            Some(Err(error)) => {
                tracing::warn!(why = in_full(&error), file = %in_hand.file, "a file was not checked");
            }
        }
    }
}

async fn check_and_keep(
    app: &App,
    path: &RelativePath,
    printer: &Arc<KnownPrinter>,
) -> Result<(), ApiError> {
    if gcode_at(app, path, Reading::IfChanged, Urgency::Whenever)
        .await?
        .is_none()
    {
        return Ok(());
    }

    let Some((record, None)) = look_up(app, path, printer).await? else {
        return Ok(());
    };

    let wanted = path.clone();
    let opened = app
        .files()
        .run(Pace::Quick, move |files| files.open_gcode(&wanted))
        .await?;

    let Some((_, file)) = opened.filter(|(version, _)| *version == record.version()) else {
        return Ok(());
    };

    let checked = apart::check_file(app, &printer.told, file).await;

    let standing = match checked {
        Ok(report) => {
            if !keep(app, path, &record, printer, report).await? {
                return Ok(());
            }

            CheckStanding::Checked
        }

        Err(error) => {
            let reason = in_full(&error);

            tracing::warn!(reason, file = %path, "a file could not be checked");
            app.checks()
                .keep_in_mind(record.uuid(), printer.fingerprint, Outcome::Failed(reason));

            CheckStanding::Failed
        }
    };

    app.notify(&Notification::FileChecked {
        check: FileChecked {
            filename: path.to_string(),
            standing,
        },
    });

    Ok(())
}

async fn keep(
    app: &App,
    path: &RelativePath,
    record: &Record,
    printer: &KnownPrinter,
    report: GcodeReport,
) -> Result<bool, ApiError> {
    let files = app.files().all().clone();
    let path = path.clone();
    let file = record.uuid();
    let check = GcodeCheck {
        checker: VERSION,
        printer: printer.fingerprint,
        json: serde_json::to_vec(&report).map_err(ApiError::UnwritableReply)?,
    };

    let kept = app.store().write(move |store| {
        let is_still_there =
            Record::find(store, &files, &path)?.is_some_and(|now| now.uuid() == file);

        if is_still_there {
            store.keep_gcode_check(file, &check)?;
        }

        Ok(is_still_there)
    });

    match kept.await {
        Err(error) if error.is_a_fault_of_the_store() => {
            tracing::warn!(%error, "what a check found is only kept until tillerd ends");
            app.checks()
                .keep_in_mind(file, printer.fingerprint, Outcome::Found(Box::new(report)));

            Ok(true)
        }

        kept => kept,
    }
}

async fn look_up(
    app: &App,
    path: &RelativePath,
    printer: &Arc<KnownPrinter>,
) -> Result<Option<(Record, Option<Outcome>)>, ApiError> {
    let files = app.files().all().clone();
    let path = path.clone();
    let made_for = Arc::clone(printer);

    let found = app.store().read(move |store| {
        let Some(record) = Record::find(store, &files, &path)? else {
            return Ok(None);
        };

        let report = store
            .gcode_check(record.uuid())?
            .filter(|check| made_for.is_what_it_was_made_for(check))
            .and_then(|check| serde_json::from_slice(&check.json).ok())
            .map(Outcome::Found);

        Ok(Some((record, report)))
    });

    Ok(found.await?.map(|(record, kept)| {
        let outcome = kept.or_else(|| app.checks().in_mind(record.uuid(), printer.fingerprint));

        (record, outcome)
    }))
}
