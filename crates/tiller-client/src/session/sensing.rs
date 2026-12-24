use serde_json::Value;
use tiller_protocol::{
    RpcError,
    calls::{
        sensors::{GetSensorMeasurements, ListSensors, SensorsChanged},
        server::GetServerConfig,
    },
};

use super::{Phase, Session, pending::Step, reply_to};
use crate::{Sensors, Topic, sensors::Reading};

const SENSOR: &str = "sensor";

impl Session {
    pub fn sensors(&self) -> &Sensors {
        &self.sensors
    }

    pub(super) fn change_sensors(&mut self, change: impl FnOnce(&mut Sensors)) {
        let before = self.sensors.revision();

        change(&mut self.sensors);

        if self.sensors.revision() != before {
            self.changes.note(Topic::Sensors);
            self.changes.note(Topic::Temperatures);
        }
    }

    pub(super) fn learn_whether_sensors_are_served(&mut self) {
        let is_served = self.has_component(SENSOR);

        self.change_sensors(|sensors| sensors.served_by(is_served));
    }

    pub(super) fn read_the_sensors(&mut self) {
        if self.server.is_none() || !matches!(self.phase, Phase::Waiting | Phase::Live) {
            return;
        }

        let is_live = self.phase == Phase::Live;

        while let Some(reading) = self.sensors.next_reading(is_live) {
            let step = Step::Sensors(reading);

            match reading {
                Reading::List => self.ask(&ListSensors { extended: true }, step),
                Reading::Units => self.ask(&GetServerConfig {}, step),
                Reading::Curves => self.ask(&GetSensorMeasurements::default(), step),
            }
        }
    }

    pub(super) fn took_the_sensors(&mut self, reading: Reading, answer: Result<Value, RpcError>) {
        let now = self.now;

        self.change_sensors(|sensors| match reading {
            Reading::List => sensors.took_the_list(reply_to::<ListSensors>(answer)),
            Reading::Units => sensors.took_the_units(reply_to::<GetServerConfig>(answer)),

            Reading::Curves => {
                sensors.took_the_curves(now, reply_to::<GetSensorMeasurements>(answer));
            }
        });
        self.read_the_sensors();
    }

    pub(super) fn heard_of_the_sensors(&mut self, changed: &SensorsChanged) {
        self.change_sensors(|sensors| sensors.heard(changed));
        self.read_the_sensors();
    }
}
