mod error;
mod heard;
mod number;
mod over_http;
mod over_mqtt;
mod readings;
mod tracking;

use std::{
    collections::BTreeMap, convert::Infallible, future::pending, pin::pin, sync::Arc,
    time::Duration,
};

use futures_util::future::join_all;
use parking_lot::Mutex;
use serde_json::{Map, Value, json};
use tiller_config::{SensorFile, SensorKind, SensorSection};
use tiller_machine::MeasuredFile;
use tiller_protocol::{
    Notification,
    calls::{
        history::AuxiliaryTotal,
        sensors::{ParameterInfo, SensorSource, SensorStatus, SensorsChanged},
    },
};
use tiller_store::MeasuredTotal;
use tokio::time::{MissedTickBehavior, interval, sleep, timeout};

pub use self::{
    error::SensorTrouble,
    tracking::{Measurement, Stage, TrackedField, Tracking},
};
use self::{
    heard::Heard,
    over_mqtt::OverMqtt,
    readings::{News, Readings},
};
use crate::{ApiError, App, Host, Limits, mqtt::Mqtt};

const BETWEEN_LOOKS_AFTER_A_MISS: Duration = Duration::from_secs(10);
const PATIENCE_IN_ANSWERS: u32 = 2;

type Values = BTreeMap<String, Result<f64, SensorTrouble>>;
type Look = Result<Values, SensorTrouble>;

pub struct Sensors {
    all: BTreeMap<String, Sensor>,
    heard: Heard,
}

pub struct Sensor {
    section: SensorSection,
    readings: Mutex<Readings>,
    over_mqtt: Option<OverMqtt>,
}

impl Sensors {
    pub fn new(sections: &BTreeMap<String, SensorSection>, mqtt: &Arc<Mqtt>) -> Self {
        Self {
            all: sections
                .iter()
                .map(|(id, section)| (id.clone(), Sensor::new(section.clone(), mqtt)))
                .collect(),
            heard: Heard::default(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    pub fn all(&self) -> &BTreeMap<String, Sensor> {
        &self.all
    }

    pub fn tracked_fields(&self) -> Vec<TrackedField> {
        self.all
            .iter()
            .flat_map(|(id, sensor)| sensor.tracked_fields(id))
            .collect()
    }

    pub fn told_totals(&self, kept: &[MeasuredTotal]) -> Vec<AuxiliaryTotal> {
        self.tracked_fields()
            .iter()
            .filter_map(|field| field.total(kept))
            .collect()
    }

    pub fn take_what_was_heard(&self) -> impl Iterator<Item = Measurement> {
        self.heard.take().into_iter()
    }

    pub async fn hear_more(&self) {
        self.heard.more().await;
    }

    pub fn find(&self, id: &str) -> Result<&Sensor, ApiError> {
        self.all
            .get(id)
            .ok_or_else(|| ApiError::SensorUnknown(id.to_owned()))
    }

    pub fn warnings(&self) -> impl Iterator<Item = String> {
        self.all.iter().flat_map(|(id, sensor)| {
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
        self.all
            .iter()
            .map(|(id, sensor)| (as_moonraker_names_it(id), sensor.as_moonraker_writes_it(id)))
            .collect()
    }

    fn record(&self) -> SensorsChanged {
        self.all
            .iter()
            .filter_map(|(id, sensor)| Some((id.clone(), sensor.readings.lock().record()?)))
            .collect()
    }
}

impl Sensor {
    fn new(section: SensorSection, mqtt: &Arc<Mqtt>) -> Self {
        let readings = Readings::new(section.parameters.keys(), section.store_size.get());
        let over_mqtt = match &section.kind {
            SensorKind::Mqtt(sensor) => Some(OverMqtt::new(mqtt, sensor)),
            SensorKind::Http(_) | SensorKind::File(_) => None,
        };

        Self {
            section,
            readings: Mutex::new(readings),
            over_mqtt,
        }
    }

    pub fn told(&self, id: &str, is_extended: bool) -> SensorStatus {
        SensorStatus {
            id: id.to_owned(),
            friendly_name: self.friendly_name(id).to_owned(),
            source: self.source(),
            values: self.readings.lock().values(),
            parameter_info: is_extended.then(|| self.parameter_info()),
            history_fields: is_extended.then(|| {
                self.tracked_fields(id)
                    .iter()
                    .map(TrackedField::info)
                    .collect()
            }),
        }
    }

    pub fn curves(&self) -> BTreeMap<String, Vec<f64>> {
        self.readings.lock().curves()
    }

    fn tracked_fields(&self, id: &str) -> Vec<TrackedField> {
        self.section
            .history
            .iter()
            .map(|(name, asked)| TrackedField {
                provider: as_moonraker_names_it(id),
                name: name.clone(),
                asked: asked.clone(),
            })
            .collect()
    }

    fn friendly_name<'a>(&'a self, id: &'a str) -> &'a str {
        self.section.friendly_name.as_deref().unwrap_or(id)
    }

    fn source(&self) -> SensorSource {
        match self.section.kind {
            SensorKind::Http(_) => SensorSource::Http,
            SensorKind::File(_) => SensorSource::File,
            SensorKind::Mqtt(_) => SensorSource::Mqtt,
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

        for (name, field) in &self.section.history {
            section.insert(
                format!("history_field_{name}"),
                json!({
                    "parameter": field.parameter,
                    "desc": field.description,
                    "strategy": field.strategy.name(),
                    "units": field.units,
                    "init_tracker": field.init_tracker,
                    "exclude_paused": field.exclude_paused,
                    "report_total": field.reports.total,
                    "report_maximum": field.reports.maximum,
                    "precision": field.precision,
                }),
            );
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

                Ok(self.values_in(&body, &sensor.paths))
            }

            SensorKind::Mqtt(_) => Ok(Values::new()),
        }
    }

    fn values_in(&self, body: &[u8], paths: &BTreeMap<String, Option<String>>) -> Values {
        let value = |(parameter, path): (&String, &Option<String>)| {
            let value = number::in_an_answer(body, path.as_deref())
                .and_then(|number| self.scaled(parameter, number));

            (parameter.clone(), value)
        };

        paths.iter().map(value).collect()
    }

    fn scaled(&self, parameter: &str, number: f64) -> Result<f64, SensorTrouble> {
        let scale = self
            .section
            .parameters
            .get(parameter)
            .map_or(1.0, |parameter| parameter.scale);

        number::scaled(number, scale)
    }

    fn take(&self, id: &str, look: Look) -> Vec<Measurement> {
        let of_this_look = |parameter: &str, value: Option<f64>| {
            let is_for_the_history = self
                .section
                .history
                .values()
                .any(|field| field.parameter == parameter);

            is_for_the_history.then(|| Measurement {
                provider: as_moonraker_names_it(id),
                parameter: parameter.to_owned(),
                value,
            })
        };

        let mut heard = look
            .iter()
            .flatten()
            .filter_map(|(parameter, value)| of_this_look(parameter, Some(*value.as_ref().ok()?)))
            .collect::<Vec<_>>();

        for news in self.readings.lock().take(look) {
            match news {
                News::IsSilent { parameter, why } => {
                    tracing::warn!(sensor = id, parameter, why, "a sensor gives no value");
                    heard.extend(of_this_look(&parameter, None));
                }

                News::SpeaksAgain { parameter } => {
                    tracing::info!(sensor = id, parameter, "a sensor gives a value again");
                }
            }
        }

        heard
    }

    fn rest(&self, at_most: Option<Duration>) -> Duration {
        let rest = if self.readings.lock().is_worth_another_look() {
            self.section.poll_interval.min(BETWEEN_LOOKS_AFTER_A_MISS)
        } else {
            self.section.poll_interval
        };

        at_most.map_or(rest, |limit| rest.min(limit))
    }
}

fn as_moonraker_names_it(id: &str) -> String {
    format!("sensor {id}")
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
    match (&sensor.section.kind, &sensor.over_mqtt) {
        (SensorKind::Mqtt(section), Some(broker)) => {
            listen(app, id, sensor, broker, &section.paths).await
        }

        _ => poll(app, id, sensor).await,
    }
}

async fn listen(
    app: &App,
    id: &str,
    sensor: &Sensor,
    broker: &OverMqtt,
    paths: &BTreeMap<String, Option<String>>,
) -> Infallible {
    loop {
        let wait = app
            .limits()
            .sensor_poll_at_most
            .map_or(sensor.section.poll_interval, |limit| {
                sensor.section.poll_interval.min(limit)
            });
        let (look, is_a_measurement) = match broker.next(wait).await {
            Ok(message) => (
                Ok(sensor.values_in(&message.payload, paths)),
                !message.is_retained,
            ),
            Err(away) => (Err(away.into()), true),
        };

        let mut heard = sensor.take(id, look);

        heard.retain(|measurement| is_a_measurement || measurement.value.is_none());
        app.sensors().heard.add(heard);
    }
}

async fn poll(app: &App, id: &str, sensor: &Sensor) -> Infallible {
    let heard = &app.sensors().heard;
    let patience = app.limits().sensor_answer * PATIENCE_IN_ANSWERS;

    loop {
        {
            let mut look = pin!(sensor.look(app.host(), app.limits()));

            let look = loop {
                match timeout(patience, &mut look).await {
                    Ok(look) => break look,
                    Err(_) => heard.add(sensor.take(id, Err(SensorTrouble::TookTooLong(patience)))),
                }
            };

            heard.add(sensor.take(id, look));
        }

        sleep(sensor.rest(app.limits().sensor_poll_at_most)).await;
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
