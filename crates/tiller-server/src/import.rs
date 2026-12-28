mod beside;
mod carrying;
mod conf;
mod error;
mod notifiers;
mod report;
mod secrets;
mod their_api;
mod their_history;

use std::{
    fs,
    os::unix::fs::MetadataExt as _,
    path::{Path, PathBuf},
};

use rustix::process::geteuid;
use serde_json::{Map, Value};
use tiller_config::{Config, ConfigFile, home_folder};
use tiller_protocol::{
    Secret,
    calls::{
        history::AllTotals,
        webcams::{Webcam, WebcamSource},
    },
};
use tiller_store::{
    Brought, BroughtItem, HistoryBrought, ImportedHistory, KeyPath, Namespace, Store, StoreError,
    WhenDifferent,
};
use toml::Table;

use self::{
    carrying::{Carried, carry},
    conf::{Conf, from_home},
    report::LeftOut,
    their_api::{Bounds, Moonraker, in_short},
};
pub use self::{error::ImportError, report::Report};
use crate::{
    Limits, WayOut, cameras, components::is_for_every_client, gcodes::record, notices, timelapse,
    webcams,
};

const FOLDER_OF_THE_CONF: &str = "config";
const USUAL_DATA_FOLDER: &str = "printer_data";
const OURS_ALONE: &str = "tiller";
const TIMELAPSE_IS_ON: &str = "enabled";

#[derive(Debug, Default)]
pub struct Order {
    pub from: Option<String>,
    pub api_key: Option<Secret>,
    pub conf: Option<PathBuf>,
    pub write_to: Option<PathBuf>,
    pub takes_theirs: bool,
}

#[derive(Default)]
struct Bringing {
    items: Vec<BroughtItem>,
    names: Vec<String>,
    history: Option<HistoryBrought>,
}

impl Bringing {
    fn add(&mut self, name: String, item: BroughtItem) {
        self.names.push(name);
        self.items.push(item);
    }
}

pub async fn import(order: Order, ours: &ConfigFile) -> Result<Report, ImportError> {
    import_within(order, ours, Bounds::default()).await
}

pub(crate) struct TheirPrints {
    pub moonraker: String,
    pub history: HistoryBrought,
    pub left_out: Vec<String>,
}

pub(crate) async fn read_prints(
    from: &str,
    api_key: Option<Secret>,
    way_out: &WayOut,
) -> Result<TheirPrints, ImportError> {
    let mut moonraker = Moonraker::at(from, api_key, way_out, Bounds::default())?;
    let mut bringing = Bringing::default();
    let mut report = Report::default();

    let about = moonraker.about().await?;

    if about.components.iter().any(|name| name == OURS_ALONE) {
        return Err(ImportError::ATillerd {
            address: moonraker.name(),
        });
    }

    bring_history(&mut moonraker, &mut bringing, &mut report).await?;

    Ok(TheirPrints {
        moonraker: moonraker.name(),
        history: bringing.history.ok_or_else(|| ImportError::NoHistory {
            moonraker: moonraker.name(),
        })?,
        left_out: report.left_out.iter().map(ToString::to_string).collect(),
    })
}

pub(crate) fn keep_prints(
    store: &Store,
    history: HistoryBrought,
) -> Result<ImportedHistory, StoreError> {
    let brought = Brought {
        items: Vec::new(),
        history: Some(history),
        when_different: WhenDifferent::KeepOurs,
    };

    Ok(store.import(&brought, record::after_an_import)?.history)
}

async fn import_within(
    order: Order,
    ours: &ConfigFile,
    bounds: Bounds,
) -> Result<Report, ImportError> {
    if order.from.is_none() && order.conf.is_none() {
        return Err(ImportError::NothingToImport);
    }

    let data = data_folder(&ours.config)?;
    let mut report = Report::default();
    let mut bringing = Bringing::default();

    let carried = match &order.conf {
        Some(conf) => {
            let carried = read_conf(conf, &data, &mut report)?;

            refuse_unless_ours(&data)?;
            Some(carried)
        }

        None => None,
    };

    let needs_the_store = order.from.is_some()
        || carried
            .as_ref()
            .is_some_and(|carried| !carried.notifiers.is_empty() || !carried.timelapse.is_empty());

    if needs_the_store {
        refuse_unless_ours(&data)?;

        let store =
            Store::open(&data, Limits::default().store).map_err(ImportError::of_the_store)?;

        if let Some(from) = &order.from {
            let mut moonraker = Moonraker::at(from, order.api_key, &WayOut::Internet, bounds)?;

            bring_from(
                &mut moonraker,
                &store,
                ours,
                carried.as_ref(),
                &mut bringing,
                &mut report,
            )
            .await?;
        }

        if let Some(carried) = &carried {
            bring_time_lapse(&mut bringing, carried.timelapse.clone())?;
            bring_notifiers(&store, carried, &mut bringing, &mut report)?;
        }

        put_into(&store, bringing, order.takes_theirs, &mut report)?;
    }

    if let Some(Carried { table, .. }) = carried {
        write_configuration(&table, order.write_to.as_deref(), &data, ours, &mut report)?;
    }

    Ok(report)
}

fn data_folder(config: &Config) -> Result<PathBuf, ImportError> {
    let data = config
        .files
        .data_folder()
        .ok_or(ImportError::NoDataFolder)?;

    if data.is_dir() {
        Ok(data)
    } else {
        Err(ImportError::DataFolderMissing { path: data })
    }
}

fn refuse_unless_ours(data: &Path) -> Result<(), ImportError> {
    let owner = fs::metadata(data)
        .map_err(|source| ImportError::FileUnreadable {
            path: data.to_owned(),
            source,
        })?
        .uid();

    if owner == geteuid().as_raw() {
        Ok(())
    } else {
        Err(ImportError::DataFolderOfSomebodyElse {
            path: data.to_owned(),
        })
    }
}

fn read_conf(path: &Path, data: &Path, report: &mut Report) -> Result<Carried, ImportError> {
    let theirs = path
        .parent()
        .filter(|folder| {
            folder
                .file_name()
                .is_some_and(|name| name == FOLDER_OF_THE_CONF)
        })
        .and_then(Path::parent);

    if let Some(theirs) = theirs
        && fs::canonicalize(theirs).ok() != fs::canonicalize(data).ok()
    {
        return Err(ImportError::ConfOfAnotherPrinter {
            conf: path.to_owned(),
            theirs: theirs.to_owned(),
            ours: data.to_owned(),
        });
    }

    let mut carried = carry(&Conf::read(path)?, data)?;

    report.left_out.append(&mut carried.left_out);

    if carried.has_the_timelapse_plugin && !carried.timelapse.contains_key(TIMELAPSE_IS_ON) {
        report.to_do.push(time_lapse_is_off());
    }

    if home_folder()
        .map(|home| home.join(USUAL_DATA_FOLDER))
        .as_deref()
        != Some(data)
    {
        if restarts_klipper(&carried.table) {
            report.to_do.push(
                "Look at `services` of each [repository.<name>]: if this printer's Klipper runs \
                 as another service than `klipper`, write that one"
                    .to_owned(),
            );
        }

        carried.table.insert(
            "files".to_owned(),
            with_the_data_folder(&carried.table, data).into(),
        );
    }

    Ok(carried)
}

fn restarts_klipper(table: &Table) -> bool {
    table
        .get("repository")
        .and_then(toml::Value::as_table)
        .into_iter()
        .flat_map(|repositories| repositories.values())
        .filter_map(|repository| repository.get("services")?.as_array())
        .flatten()
        .any(|service| service.as_str() == Some(tiller_config::KLIPPER))
}

fn with_the_data_folder(table: &Table, data: &Path) -> Table {
    let mut files = table
        .get("files")
        .and_then(toml::Value::as_table)
        .cloned()
        .unwrap_or_default();

    files.insert("data".to_owned(), data.display().to_string().into());
    files
}

fn time_lapse_is_off() -> String {
    "Time-lapses are off in tillerd until you turn them on (docs/timelapse.md). Take the \
     plugin's timelapse.cfg out of printer.cfg first"
        .to_owned()
}

async fn bring_from(
    moonraker: &mut Moonraker<'_>,
    store: &Store,
    ours: &ConfigFile,
    carried: Option<&Carried>,
    bringing: &mut Bringing,
    report: &mut Report,
) -> Result<(), ImportError> {
    let about = moonraker.about().await?;

    report.moonraker = Some(format!(
        "{}, Moonraker {}",
        moonraker.name(),
        in_short(&about.moonraker_version)
    ));

    bring_history(moonraker, bringing, report).await?;
    bring_items(moonraker, bringing, report).await?;
    bring_webcams(moonraker, store, ours, carried, bringing, report).await?;

    let users = or_left_out(moonraker.users().await, "users", report)?.unwrap_or_default();

    if !users.is_empty() {
        report.to_do.push(format!(
            "Add your users again, with a password: {}. Moonraker gives no passwords away",
            users.join(", ")
        ));
    }

    report.left_out.push(LeftOut::new(
        "the API key",
        "tillerd has one of its own: give it to every slicer and phone that used Moonraker's",
    ));

    if about.components.iter().any(|name| name == "spoolman") {
        report.left_out.push(LeftOut::new(
            "the active spool",
            "choose it again, so that no filament is taken off the wrong one",
        ));
    }

    Ok(())
}

async fn bring_history(
    moonraker: &mut Moonraker<'_>,
    bringing: &mut Bringing,
    report: &mut Report,
) -> Result<(), ImportError> {
    let jobs = or_left_out(moonraker.jobs().await, "the history", report)?;
    let Some(jobs) = jobs else {
        return Ok(());
    };
    let AllTotals {
        job_totals,
        auxiliary_totals,
    } = moonraker.totals().await?;

    let read = their_history::read(jobs);

    for (count, why) in [
        (
            read.unreadable,
            "what Moonraker keeps of them cannot be read",
        ),
        (
            read.without_measurements,
            "they came without what sensors measured, which is far too much",
        ),
    ] {
        if count > 0 {
            report
                .left_out
                .push(LeftOut::new(format!("prints ({count})"), why));
        }
    }

    if !auxiliary_totals.is_empty() {
        report.left_out.push(LeftOut::new(
            format!("totals ({})", auxiliary_totals.len()),
            "what sensors measured is added up anew by tillerd, while each print keeps its own",
        ));
    }

    bringing.history = Some(HistoryBrought {
        jobs: read.jobs,
        totals: their_history::totals(&job_totals),
    });

    Ok(())
}

async fn bring_items(
    moonraker: &mut Moonraker<'_>,
    bringing: &mut Bringing,
    report: &mut Report,
) -> Result<(), ImportError> {
    let Some(namespaces) = or_left_out(moonraker.namespaces().await, "the database", report)?
    else {
        return Ok(());
    };

    for name in namespaces {
        if !is_for_every_client(&name) || name == webcams::NAMESPACE {
            continue;
        }

        let place = in_short(&name);
        let Some(items) = or_left_out(moonraker.items(&name).await, &place, report)? else {
            continue;
        };

        if name == timelapse::NAMESPACE {
            bring_kept_time_lapse(bringing, items, report)?;
            continue;
        }

        for (key, value) in items {
            let named = format!("{place}: {}", in_short(&key));

            match (Namespace::parse(&name), KeyPath::listed(vec![key])) {
                (Ok(namespace), Ok(key)) => bringing.add(
                    named,
                    BroughtItem {
                        namespace,
                        key,
                        value,
                    },
                ),

                (Err(error), _) | (_, Err(error)) => {
                    report.left_out.push(LeftOut::new(named, error.to_string()));
                }
            }
        }
    }

    Ok(())
}

fn bring_kept_time_lapse(
    bringing: &mut Bringing,
    mut kept: Map<String, Value>,
    report: &mut Report,
) -> Result<(), StoreError> {
    let Some(Value::Object(settings)) = kept.remove(timelapse::KEY) else {
        return Ok(());
    };

    if !settings.contains_key(TIMELAPSE_IS_ON) && !report.to_do.contains(&time_lapse_is_off()) {
        report.to_do.push(time_lapse_is_off());
    }

    bring_time_lapse(bringing, settings)
}

fn bring_time_lapse(
    bringing: &mut Bringing,
    settings: Map<String, Value>,
) -> Result<(), StoreError> {
    for (setting, value) in settings {
        let item = BroughtItem {
            namespace: Namespace::parse(timelapse::NAMESPACE)?,
            key: KeyPath::listed(vec![timelapse::KEY.to_owned(), setting.clone()])?,
            value,
        };
        let earlier = bringing
            .items
            .iter_mut()
            .find(|known| known.namespace == item.namespace && known.key == item.key);

        match earlier {
            Some(earlier) => *earlier = item,
            None => bringing.add(format!("time-lapse: {}", in_short(&setting)), item),
        }
    }

    Ok(())
}

async fn bring_webcams(
    moonraker: &mut Moonraker<'_>,
    store: &Store,
    ours: &ConfigFile,
    carried: Option<&Carried>,
    bringing: &mut Bringing,
    report: &mut Report,
) -> Result<(), ImportError> {
    let theirs = or_left_out(moonraker.webcams().await, "the cameras", report)?.unwrap_or_default();
    let known = webcams::known(&ours.config, store)?;

    for theirs in theirs {
        let Ok(webcam) = serde_json::from_value::<Webcam>(theirs) else {
            report.left_out.push(LeftOut::new(
                "a camera",
                "what Moonraker keeps of it cannot be read",
            ));
            continue;
        };

        let named = format!("the camera \"{}\"", in_short(&webcam.name));
        let is_in_the_written_file = carried.is_some() && webcam.source == WebcamSource::Config;
        let is_taken = known
            .iter()
            .any(|known| known.name == webcam.name && known.uid != webcam.uid);

        if is_in_the_written_file {
            continue;
        }

        if is_taken {
            report.left_out.push(LeftOut::new(
                named,
                "there is another one of that name here",
            ));
        } else if cameras::address::is_ours(&webcam.stream_url) {
            report
                .left_out
                .push(LeftOut::new(named, "it is one of another tillerd's own"));
        } else {
            bringing.add(named, webcams::as_stored(&webcam)?);
        }
    }

    Ok(())
}

fn bring_notifiers(
    store: &Store,
    carried: &Carried,
    bringing: &mut Bringing,
    report: &mut Report,
) -> Result<(), ImportError> {
    let limit = Limits::default().notice_receivers;
    let mut known = notices::receivers(store)
        .into_iter()
        .map(|receiver| (receiver.name, receiver.id))
        .collect::<Vec<_>>();

    for notifier in &carried.notifiers {
        let place = format!("[notifier {}]", notifier.name);
        let is_known = known.iter().any(|(_, id)| *id == notifier.id);
        let is_taken = known
            .iter()
            .any(|(name, id)| *name == notifier.name && *id != notifier.id);

        if is_taken {
            report.left_out.push(LeftOut::new(
                place,
                "there is another receiver of that name here",
            ));
            continue;
        }

        if !is_known && known.len() >= limit {
            report.left_out.push(LeftOut::new(
                place,
                format!("there are {limit} receivers of notices already, no more fit"),
            ));
            continue;
        }

        if !is_known {
            known.push((notifier.name.clone(), notifier.id.clone()));
        }

        bringing.add(
            format!("the receiver of notices \"{}\"", notifier.name),
            BroughtItem {
                namespace: Namespace::parse(notices::NAMESPACE)?,
                key: notices::key_of(&notifier.id)?,
                value: notifier.record.clone(),
            },
        );
    }

    Ok(())
}

fn put_into(
    store: &Store,
    bringing: Bringing,
    takes_theirs: bool,
    report: &mut Report,
) -> Result<(), ImportError> {
    let Bringing {
        items,
        names,
        history,
    } = bringing;
    let has_history = history.is_some();

    let brought = Brought {
        items,
        history,
        when_different: if takes_theirs {
            WhenDifferent::TakeTheirs
        } else {
            WhenDifferent::KeepOurs
        },
    };

    let came = store.import(&brought, record::after_an_import)?;

    report.take_in(names, came, has_history);

    Ok(())
}

fn write_configuration(
    table: &Table,
    write_to: Option<&Path>,
    data: &Path,
    ours: &ConfigFile,
    report: &mut Report,
) -> Result<(), ImportError> {
    let text = toml::to_string_pretty(table)?;

    let read = ConfigFile::read(Path::new("tiller.toml"), &text)?;

    let written = match write_to {
        Some(path) => beside::write_to(&from_home(&path.display().to_string()), &text)?,
        None => beside::write_beside(data, &text)?,
    };

    let in_place = ours
        .path
        .clone()
        .unwrap_or_else(|| "/etc/tiller/tiller.toml".into());

    report.to_do.push(format!(
        "Look through {}, then put it in the place of {}: until then nothing in it holds. It may \
         have passwords in it, so only you can read it",
        written.path.display(),
        in_place.display()
    ));

    if read.config.access.force_logins {
        report.to_do.push(
            "Add a user before anything else: `force_logins` holds from the first one on, and \
             until then everybody in `trusted_networks` comes in without a sign-in"
                .to_owned(),
        );
    }

    report.to_do.push(
        "Moonraker and tillerd cannot share a port: stop Moonraker, and keep it from starting \
         again, before tillerd takes over"
            .to_owned(),
    );
    report.carried = sections_of(table);
    report.written = Some(written);

    Ok(())
}

fn sections_of(table: &Table) -> Vec<String> {
    table
        .iter()
        .flat_map(|(section, value)| {
            let options = value.as_table().cloned().unwrap_or_default();
            let are_named = options.values().all(toml::Value::is_table) && !options.is_empty();

            if are_named {
                options
                    .keys()
                    .map(|name| format!("[{section}.{name}]"))
                    .collect::<Vec<_>>()
            } else {
                let keys = options.keys().cloned().collect::<Vec<_>>();

                vec![format!("[{section}] {}", keys.join(", "))]
            }
        })
        .collect()
}

fn or_left_out<T>(
    answer: Result<T, ImportError>,
    what: &str,
    report: &mut Report,
) -> Result<Option<T>, ImportError> {
    match answer {
        Err(ImportError::Refused { status, words, .. }) => {
            report.left_out.push(LeftOut::new(
                what,
                format!("Moonraker refused it with {status}: {words}"),
            ));

            Ok(None)
        }

        other => other.map(Some),
    }
}

#[cfg(test)]
mod tests;
