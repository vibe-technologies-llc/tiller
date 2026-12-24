use tiller_protocol::{
    Call,
    calls::sensors::{
        GetSensor, GetSensorMeasurements, ListSensors, SensorList, SensorMeasurements, SensorStatus,
    },
};

pub use crate::sensors::run;
use crate::{ApiError, App, Context, Registry, RegistryError, Route, sensors::Sensors};

pub fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.add(
        ListSensors::METHOD,
        Some(Route::get("/server/sensors/list")),
        list,
    )?;
    registry.add(
        GetSensor::METHOD,
        Some(Route::get("/server/sensors/info")),
        one,
    )?;
    registry.add(
        GetSensorMeasurements::METHOD,
        Some(Route::get("/server/sensors/measurements")),
        measurements,
    )
}

fn configured(app: &App) -> Result<&Sensors, ApiError> {
    let sensors = app.sensors();

    if sensors.is_empty() {
        Err(ApiError::MethodNotFound)
    } else {
        Ok(sensors)
    }
}

async fn list(context: Context, asked: ListSensors) -> Result<SensorList, ApiError> {
    Ok(SensorList {
        sensors: configured(&context.app)?
            .all()
            .iter()
            .map(|(id, sensor)| (id.clone(), sensor.told(id, asked.extended)))
            .collect(),
    })
}

async fn one(context: Context, asked: GetSensor) -> Result<SensorStatus, ApiError> {
    let sensor = configured(&context.app)?.find(&asked.sensor)?;

    Ok(sensor.told(&asked.sensor, asked.extended))
}

async fn measurements(
    context: Context,
    asked: GetSensorMeasurements,
) -> Result<SensorMeasurements, ApiError> {
    let sensors = configured(&context.app)?;

    match asked.sensor.filter(|id| !id.is_empty()) {
        Some(id) => {
            let curves = sensors.find(&id)?.curves();

            Ok(SensorMeasurements::from([(id, curves)]))
        }

        None => Ok(sensors
            .all()
            .iter()
            .map(|(id, sensor)| (id.clone(), sensor.curves()))
            .collect()),
    }
}
