mod error;
mod number;
mod over_http;
mod readings;

use std::{collections::BTreeMap, convert::Infallible, future::pending, pin::pin, time::Duration};

use futures_util::future::join_all;
use parking_lot::Mutex;
use serde_json::{Map, Value, json};
use tiller_config::{SensorFile, SensorKind, SensorSection};
use tiller_machine::MeasuredFile;
use tiller_protocol::{
    Notification,
    calls::sensors::{ParameterInfo, SensorSource, SensorStatus, SensorsChanged},
};
use tokio::time::{MissedTickBehavior, interval, sleep, timeout};

pub use self::error::SensorTrouble;
use self::readings::{News, Readings};
use crate::{ApiError, App, Host, Limits};

const BETWEEN_LOOKS_AFTER_A_MISS: Duration = Duration::from_secs(10);
const PATIENCE_IN_ANSWERS: u32 = 2;

type Values = BTreeMap<String, Result<f64, SensorTrouble>>;
type Look = Result<Values, SensorTrouble>;

pub struct Sensors(BTreeMap<String, Sensor>);

pub struct Sensor {
    section: SensorSection,
    readings: Mutex<Readings>,
}

impl Sensors {
    pub fn new(sections: &BTreeMap<String, SensorSection>) -> Self {
        Self(
            sections
                .iter()
                .map(|(id, section)| (id.clone(), Sensor::new(section.clone())))
                .collect(),
        )
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn all(&self) -> &BTreeMap<String, Sensor> {
        &self.0
    }

    pub fn find(&self, id: &str) -> Result<&Sensor, ApiError> {
        self.0
            .get(id)
            .ok_or_else(|| ApiError::SensorUnknown(id.to_owned()))
    }

    pub fn warnings(&self) -> impl Iterator<Item = String> {
        self.0.iter().flat_map(|(id, sensor)| {
            sensor
                .readings
                .lock()
                .troubles()
                .map(|(parameter, why)| {
                    format!("Sensor '{id}' gives no value for '{parameter}': {why}")
                })
                .collect::<Vec<_>>()
        })
    }

    pub fn sections_as_moonraker_names_them(&self) -> Map<String, Value> {
        self.0
            .iter()
            .map(|(id, sensor)| (format!("sensor {id}"), sensor.as_moonraker_writes_it(id)))
            .collect()
    }

    fn record(&self) -> SensorsChanged {
        self.0
            .iter()
            .filter_map(|(id, sensor)| Some((id.clone(), sensor.readings.lock().record()?)))
            .collect()
    }
}

impl Sensor {
    fn new(section: SensorSection) -> Self {
        let readings = Readings::new(section.parameters.keys(), section.store_size.get());

        Self {
            section,
            readings: Mutex::new(readings),
        }
    }

    pub fn told(&self, id: &str, is_extended: bool) -> SensorStatus {
        SensorStatus {
            id: id.to_owned(),
            friendly_name: self.friendly_name(id).to_owned(),
            source: self.source(),
            values: self.readings.lock().values(),
            parameter_info: is_extended.then(|| self.parameter_info()),
            history_fields: is_extended.then(Vec::new),
        }
    }

    pub fn curves(&self) -> BTreeMap<String, Vec<f64>> {
        self.readings.lock().curves()
    }

    fn friendly_name<'a>(&'a self, id: &'a str) -> &'a str {
        self.section.friendly_name.as_deref().unwrap_or(id)
    }

    fn source(&self) -> SensorSource {
        match self.section.kind {
            SensorKind::Http(_) => SensorSource::Http,
            SensorKind::File(_) => SensorSource::File,
        }
    }

    fn parameter_info(&self) -> Vec<ParameterInfo> {
        self.section
            .parameters
            .iter()
            .map(|(name, parameter)| ParameterInfo {
                name: name.clone(),
                units: parameter.units.clone(),
            })
            .collect()
    }

    fn as_moonraker_writes_it(&self, id: &str) -> Value {
        let mut section = Map::from_iter([
            ("type".to_owned(), json!(self.source())),
            ("name".to_owned(), json!(self.friendly_name(id))),
            (
                "sensor_store_size".to_owned(),
                json!(self.section.store_size.get()),
            ),
        ]);

        for (name, parameter) in &self.section.parameters {
            let units = parameter
                .units
                .iter()
                .map(|units| ("units".to_owned(), json!(units)))
                .collect();

            section.insert(format!("parameter_{name}"), Value::Object(units));
        }

        Value::Object(section)
    }

    async fn look(&self, host: &Host, limits: &Limits) -> Look {
        match &self.section.kind {
            SensorKind::File(sensor) => {
                let mut values = Values::new();

                for (parameter, file) in &sensor.files {
                    let measured = host.machine().measure(measured_file(file)).await;

                    let value = measured
                        .map_err(SensorTrouble::from)
                        .and_then(|text| self.scaled(parameter, number::in_text(&text)?));

                    values.insert(parameter.clone(), value);
                }

                Ok(values)
            }

            SensorKind::Http(sensor) => {
                let body = over_http::ask(host, limits, sensor).await?;

                let value = |(parameter, path): (&String, &Option<String>)| {
                    let value = number::in_an_answer(&body, path.as_deref())
                        .and_then(|number| self.scaled(parameter, number));

                    (parameter.clone(), value)
                };

                Ok(sensor.paths.iter().map(value).collect())
            }
        }
    }

    fn scaled(&self, parameter: &str, number: f64) -> Result<f64, SensorTrouble> {
        let scale = self
            .section
            .parameters
            .get(parameter)
            .map_or(1.0, |parameter| parameter.scale);

        number::scaled(number, scale)
    }

    fn take(&self, id: &str, look: Look) {
        for news in self.readings.lock().take(look) {
            match news {
                News::IsSilent { parameter, why } => {
                    tracing::warn!(sensor = id, parameter, why, "a sensor gives no value");
                }

                News::SpeaksAgain { parameter } => {
                    tracing::info!(sensor = id, parameter, "a sensor gives a value again");
                }
            }
        }
    }

    fn rest(&self) -> Duration {
        if self.readings.lock().is_worth_another_look() {
            self.section.poll_interval.min(BETWEEN_LOOKS_AFTER_A_MISS)
        } else {
            self.section.poll_interval
        }
    }
}

fn measured_file(file: &SensorFile) -> MeasuredFile {
    MeasuredFile {
        folder: file.folder.path(),
        names_a_device_in: file.folder.names_a_device_in(),
        device: file.device.clone(),
        file: file.file.clone(),
    }
}

pub async fn run(app: &App) -> Infallible {
    if app.sensors().is_empty() {
        pending::<()>().await;
    }

    let following = app
        .sensors()
        .all()
        .iter()
        .map(|(id, sensor)| follow(app, id, sensor));

    tokio::select! {
        never = record(app) => never,
        _ = join_all(following) => pending().await,
    }
}

async fn follow(app: &App, id: &str, sensor: &Sensor) -> Infallible {
    let patience = app.limits().sensor_answer * PATIENCE_IN_ANSWERS;

    loop {
        {
            let mut look = pin!(sensor.look(app.host(), app.limits()));

            let look = loop {
                match timeout(patience, &mut look).await {
                    Ok(look) => break look,
                    Err(_) => sensor.take(id, Err(SensorTrouble::TookTooLong(patience))),
                }
            };

            sensor.take(id, look);
        }

        sleep(sensor.rest()).await;
    }
}

async fn record(app: &App) -> Infallible {
    let mut ticks = interval(app.limits().sensor_every);

    ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);

    loop {
        ticks.tick().await;

        let changed = app.sensors().record();

        if !changed.is_empty() {
            app.notify(&Notification::SensorsChanged { changed });
        }
    }
}
