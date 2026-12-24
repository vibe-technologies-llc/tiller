use std::{
    collections::{BTreeMap, BTreeSet},
    convert::Infallible,
};

use serde::Deserialize;
use tiller_firmware::Hold;
use tiller_protocol::{
    Call,
    calls::{
        printer::ObjectSelection,
        server::{GcodeStore, GetGcodeStore, GetTemperatureStore, TemperatureStore},
    },
    objects::HEATERS,
};
use tokio::time::interval;

use crate::{ApiError, App, Context, Registry, RegistryError, Route};

#[derive(Deserialize)]
struct Sensors {
    #[serde(default)]
    include_monitors: bool,
}

#[derive(Deserialize)]
struct Newest {
    count: Option<usize>,
}

pub fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.add(
        GetTemperatureStore::METHOD,
        Some(Route::get("/server/temperature_store")),
        temperature_store,
    )?;
    registry.add(
        GetGcodeStore::METHOD,
        Some(Route::get("/server/gcode_store")),
        gcode_store,
    )
}

async fn temperature_store(
    context: Context,
    Sensors { include_monitors }: Sensors,
) -> Result<TemperatureStore, ApiError> {
    let temperatures = context.app.data_store().temperatures.lock();

    Ok(temperatures.stored(include_monitors))
}

async fn gcode_store(context: Context, Newest { count }: Newest) -> Result<GcodeStore, ApiError> {
    let console = context.app.data_store().console.lock();

    Ok(GcodeStore {
        gcode_store: console.newest(count),
    })
}

pub async fn run(app: &App) -> Infallible {
    let _listing = hold_all_of(app, [HEATERS]);
    let mut followed = BTreeSet::new();
    let mut _sensors: Option<Hold> = None;
    let mut readings = interval(app.limits().temperature_every);

    loop {
        readings.tick().await;

        let listed = sample(app);

        if listed != followed {
            _sensors = Some(hold_all_of(app, listed.iter().map(String::as_str)));
            followed = listed;
        }
    }
}

fn sample(app: &App) -> BTreeSet<String> {
    let mut temperatures = app.data_store().temperatures.lock();

    app.firmware()
        .read(|snapshot| temperatures.sample(&snapshot.status));
    temperatures.listed().clone()
}

fn hold_all_of<'a>(app: &App, objects: impl IntoIterator<Item = &'a str>) -> Hold {
    let selection: ObjectSelection = objects
        .into_iter()
        .map(|object| (object.to_owned(), None))
        .collect::<BTreeMap<_, _>>();

    app.firmware().hold(selection)
}
