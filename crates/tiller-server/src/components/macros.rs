mod trying;

use std::{path::Path, sync::Arc, time::SystemTime};

use jiff::{Timestamp, tz::TimeZone};
use tiller_files::{Address, Change, Files, FilesError, RelativePath, Rewrite};
use tiller_macros::{ConfigFolder, Plan, SHIPPED, Surroundings, name_of_the_copy};
use tiller_protocol::{
    Call,
    calls::{
        checks::TryMacroOut,
        macros::{LookAtMacros, MacroSetup, MacrosSetUp, SetUpMacros, SetupStep},
    },
};

use self::trying::try_out;
use super::files::announce;
use crate::{
    ApiError, App, Context, Registry, RegistryError, Route,
    files::{GCODES, Pace},
    klippers_config::{ToldOfTheConfig, lacks_module, told},
};

const ROOT: &str = "config";
const USUAL_FILE: &str = "printer.cfg";
const LARGEST_FILE: u64 = 1024 * 1024;
const PURGE_SECTION: &str = "purge";
const LOOK: &str = "/tiller/macros/look";

pub fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.add(LookAtMacros::METHOD, Some(Route::get(LOOK)), look)?;
    registry.serve_also_at(LookAtMacros::METHOD, Route::post(LOOK))?;
    registry.add(
        SetUpMacros::METHOD,
        Some(Route::post("/tiller/macros/set_up")),
        set_up,
    )?;
    registry.add(
        TryMacroOut::METHOD,
        Some(Route::post("/tiller/macros/try_out")),
        try_out,
    )
}

struct ConfigRoot<'f>(&'f Files);

fn address(path: &str) -> Result<Address, FilesError> {
    Ok(Address::new(ROOT, RelativePath::parse(path)?))
}

impl ConfigFolder for ConfigRoot<'_> {
    type Refusal = FilesError;

    fn read(&self, path: &str) -> Result<Option<Vec<u8>>, FilesError> {
        self.0.read_whole(&address(path)?, LARGEST_FILE)
    }

    fn names_in(&self, folder: &str) -> Result<Vec<String>, FilesError> {
        self.0.names_in(&address(folder)?)
    }

    fn inside(&self, absolute: &str) -> Option<String> {
        Some(self.0.path_inside(ROOT, Path::new(absolute))?.to_string())
    }

    fn refusal_to_change(&self, path: &str) -> Option<FilesError> {
        address(path)
            .and_then(|address| self.0.refuse_unless_replaceable(&address))
            .err()
    }
}

fn plan(
    app: &App,
    files: &Files,
    told: &ToldOfTheConfig,
    steps: Option<&[SetupStep]>,
) -> Result<Plan, FilesError> {
    files.root(ROOT)?;

    let inside = |named: &Path| {
        files
            .path_inside(ROOT, named)
            .map(|path| path.to_string())
            .ok_or_else(|| named.display().to_string())
    };

    let main = match told.file.as_deref().map(inside) {
        None => USUAL_FILE.to_owned(),
        Some(Ok(main)) => main,

        Some(Err(elsewhere)) => {
            let why = format!(
                "Klipper reads {elsewhere}, which is not in the folder of configuration files \
                 tillerd serves"
            );

            return Ok(Plan::impossible(&elsewhere, why));
        }
    };

    let gcodes = files.root(GCODES).ok();
    let written = app.config_file().written.get(PURGE_SECTION);

    let around = Surroundings {
        main: &main,
        loaded: told.loaded.as_ref(),
        gcodes: gcodes.as_ref().and_then(|root| root.folder().to_str()),
        is_set_elsewhere: &|key| written.is_some_and(|written| written.contains_key(key)),
        lacks_module: &|name| {
            told.klipper
                .as_deref()
                .is_some_and(|klipper| lacks_module(klipper, name))
        },
        shipped: &SHIPPED,
    };

    Ok(Plan::make(&ConfigRoot(files), &around, steps))
}

async fn look(context: Context, asked: LookAtMacros) -> Result<MacroSetup, ApiError> {
    let app = context.app;
    let told = told(&app, app.limits().klipper_tells_its_configuration).await;
    let looking = app.clone();

    app.files()
        .run(Pace::Quick, move |files| {
            Ok(plan(&looking, files, &told, asked.steps.as_deref())?.setup)
        })
        .await
}

async fn set_up(context: Context, asked: SetUpMacros) -> Result<MacrosSetUp, ApiError> {
    let app = context.app;
    let told = told(&app, app.limits().klipper_tells_its_configuration).await;
    let working = app.clone();
    let now = SystemTime::now();

    app.files()
        .run(Pace::Quick, move |files| {
            carry_out(&working, files, &told, &asked, now)
        })
        .await
}

fn carry_out(
    app: &App,
    files: &Arc<Files>,
    told: &ToldOfTheConfig,
    asked: &SetUpMacros,
    now: SystemTime,
) -> Result<MacrosSetUp, FilesError> {
    let shown = plan(app, files, told, Some(&asked.steps))?;

    if shown.setup.token != asked.token {
        return Ok(nothing_done(
            "Nothing was changed: the configuration is not what was shown any more.",
            shown.setup,
        ));
    }

    if shown.edits.is_empty() {
        return Ok(nothing_done("There is nothing to change.", shown.setup));
    }

    let rewrites = rewrites_of(files, shown, now)?;
    let copies = rewrites
        .iter()
        .filter_map(|rewrite| Some(rewrite.copy.as_ref()?.path.to_string()))
        .collect();

    let changes = match files.rewrite(rewrites) {
        Ok(changes) => changes,

        Err(FilesError::ChangedMeanwhile(file)) => {
            return Ok(nothing_done(
                &format!("Nothing was changed: {file} was changed meanwhile."),
                plan(app, files, told, Some(&asked.steps))?.setup,
            ));
        }

        Err(error) => return Err(error),
    };

    tell_of(app, changes);

    Ok(MacrosSetUp {
        is_done: true,
        words: "Klipper takes this over once it is restarted.".to_owned(),
        copies,
        setup: plan(app, files, told, None)?.setup,
    })
}

fn nothing_done(words: &str, setup: MacroSetup) -> MacrosSetUp {
    MacrosSetUp {
        is_done: false,
        words: words.to_owned(),
        copies: Vec::new(),
        setup,
    }
}

fn rewrites_of(files: &Files, plan: Plan, now: SystemTime) -> Result<Vec<Rewrite>, FilesError> {
    let moment = as_klipper_writes_it(now);

    plan.edits
        .into_iter()
        .map(|edit| {
            let is_taken = |copy: &str| {
                !matches!(
                    address(copy).and_then(|copy| files.is_taken(&copy)),
                    Ok(false)
                )
            };

            let copy = edit
                .before
                .is_some()
                .then(|| {
                    address(&name_of_the_copy(
                        &plan.config,
                        &edit.path,
                        &moment,
                        is_taken,
                    ))
                })
                .transpose()?;

            Ok(Rewrite {
                address: address(&edit.path)?,
                before: edit.before,
                after: edit.after,
                copy,
            })
        })
        .collect()
}

fn as_klipper_writes_it(moment: SystemTime) -> String {
    Timestamp::try_from(moment)
        .unwrap_or_default()
        .to_zoned_datetime(TimeZone::system())
        .strftime("%Y%m%d_%H%M%S")
        .to_string()
}

fn tell_of(app: &App, changes: Vec<Change>) {
    for change in changes {
        let told = announce(app, change);

        tracing::info!(file = told.item.path, "klipper's configuration was changed");
    }
}
