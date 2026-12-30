mod fan;
mod filament;
mod job;
mod klippy;
mod light;
mod macros;
mod names;
mod parts;
mod pin;
mod thermal;
mod z_reference;

use std::mem;

use serde::de::DeserializeOwned;
use serde_json::Value;
use tiller_protocol::{
    StatusTree,
    calls::{power::WaitingPower, printer::ZReference, server::FileMetadata},
    objects::{
        self, BedMesh, Cartographer, GcodeMove, Heaters, JobState, ManualProbe, MotionReport,
        PauseResume, Toolhead, Webhooks,
    },
};

use self::z_reference::z_reference;
pub use self::{
    fan::Fan,
    filament::FilamentSensor,
    job::{Job, Layer, TimeLeft},
    klippy::Klippy,
    light::{Channel, Channels, Led, Light, LightColor},
    macros::{Macro, MacroParameter},
    parts::PrintedObject,
    pin::Pin,
    thermal::{ExtruderLimits, Heater, Sensor},
};
pub(crate) use self::{
    job::{file_name, words_for},
    names::display_name,
};
use crate::{Action, Reading, Units, file_check::AskedCheck, format};

const FINEST_KEPT_OFFSET: f64 = 0.000_5;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Printer {
    klippy: Klippy,
    status: StatusTree,
    metadata: Option<FileMetadata>,
    waiting_power: WaitingPower,
    asked_check: Option<AskedCheck>,
    units: Units,
    heaters: Vec<Heater>,
    sensors: Vec<Sensor>,
    fans: Vec<Fan>,
    pins: Vec<Pin>,
    lights: Vec<Light>,
    filament_sensors: Vec<FilamentSensor>,
    macros: Vec<Macro>,
    printed_objects: Vec<PrintedObject>,
    toolhead: Toolhead,
    gcode_move: GcodeMove,
    motion: MotionReport,
    bed_mesh: BedMesh,
    cartographer: Cartographer,
    manual_probe: ManualProbe,
    job: Job,
    is_paused: bool,
}

impl Printer {
    pub fn klippy(&self) -> &Klippy {
        &self.klippy
    }

    pub fn status(&self) -> &StatusTree {
        &self.status
    }

    pub fn raw(&self, object: &str) -> Option<&Value> {
        self.status.raw(object)
    }

    pub fn units(&self) -> Units {
        self.units
    }

    pub fn has(&self, object: &str) -> bool {
        self.status.raw(object).is_some()
    }

    pub fn heaters(&self) -> &[Heater] {
        &self.heaters
    }

    pub fn heater(&self, object: &str) -> Option<&Heater> {
        self.heaters.iter().find(|heater| heater.object == object)
    }

    pub fn active_extruder(&self) -> Option<&Heater> {
        self.heater(&self.toolhead.extruder)
    }

    pub fn sensors(&self) -> &[Sensor] {
        &self.sensors
    }

    pub fn sensor(&self, object: &str) -> Option<&Sensor> {
        self.sensors.iter().find(|sensor| sensor.object == object)
    }

    pub fn fans(&self) -> &[Fan] {
        &self.fans
    }

    pub fn fan(&self, object: &str) -> Option<&Fan> {
        self.fans.iter().find(|fan| fan.object == object)
    }

    pub fn pins(&self) -> &[Pin] {
        &self.pins
    }

    pub fn pin(&self, object: &str) -> Option<&Pin> {
        self.pins.iter().find(|pin| pin.object == object)
    }

    pub fn lights(&self) -> &[Light] {
        &self.lights
    }

    pub fn light(&self, object: &str) -> Option<&Light> {
        self.lights.iter().find(|light| light.object == object)
    }

    pub fn filament_sensors(&self) -> &[FilamentSensor] {
        &self.filament_sensors
    }

    pub fn macros(&self) -> &[Macro] {
        &self.macros
    }

    pub fn find_macro(&self, name: &str) -> Option<&Macro> {
        self.macros
            .iter()
            .find(|known| known.name.eq_ignore_ascii_case(name))
    }

    pub fn printed_objects(&self) -> &[PrintedObject] {
        &self.printed_objects
    }

    pub fn toolhead(&self) -> &Toolhead {
        &self.toolhead
    }

    pub fn motion(&self) -> &MotionReport {
        &self.motion
    }

    pub fn gcode_move(&self) -> &GcodeMove {
        &self.gcode_move
    }

    pub fn manual_probe(&self) -> ManualProbe {
        self.manual_probe
    }

    pub fn speed_factor(&self) -> f64 {
        self.gcode_move.speed_factor
    }

    pub fn flow(&self) -> f64 {
        self.gcode_move.extrude_factor
    }

    pub fn z_offset(&self) -> f64 {
        self.gcode_move.homing_origin[2]
    }

    pub fn z_reference(&self) -> Option<ZReference> {
        z_reference(&self.status)
    }

    pub fn has_an_offset_to_keep(&self) -> bool {
        self.z_offset().abs() >= FINEST_KEPT_OFFSET && self.z_reference().is_some()
    }

    pub fn shown_z_offset(&self) -> String {
        if self.has(objects::GCODE_MOVE) {
            format::offset(self.z_offset())
        } else {
            format::UNKNOWN.to_owned()
        }
    }

    pub fn bed_mesh(&self) -> &BedMesh {
        &self.bed_mesh
    }

    pub fn cartographer(&self) -> &Cartographer {
        &self.cartographer
    }

    pub fn job(&self) -> &Job {
        &self.job
    }

    pub fn metadata(&self) -> Option<&FileMetadata> {
        self.metadata.as_ref()
    }

    pub fn waiting_power(&self) -> &WaitingPower {
        &self.waiting_power
    }

    pub fn waits_for_power(&self) -> bool {
        self.waiting_power != WaitingPower::default()
    }

    pub(crate) fn asked_check(&self) -> Option<&AskedCheck> {
        self.asked_check.as_ref()
    }

    pub(crate) fn asked_check_mut(&mut self) -> &mut Option<AskedCheck> {
        &mut self.asked_check
    }

    pub fn is_paused(&self) -> bool {
        self.is_paused || self.job.state == JobState::Paused
    }

    pub fn job_state(&self) -> JobState {
        match self.job.state {
            JobState::Printing if self.is_paused => JobState::Paused,
            state => state,
        }
    }

    pub fn has_a_job(&self) -> bool {
        self.is_paused() || self.job.is_active()
    }

    pub fn job_actions(&self) -> [Action; 2] {
        let pause_or_resume = if self.is_paused() {
            Action::Resume
        } else {
            Action::Pause
        };

        [pause_or_resume, Action::Cancel]
    }

    pub(crate) fn has_something_to_show(&self) -> bool {
        !self.heaters.is_empty() || self.has_a_job() || self.manual_probe.is_active
    }

    pub(crate) fn set_klippy(&mut self, klippy: Klippy) -> bool {
        let is_new = self.klippy != klippy;

        self.klippy = klippy;
        is_new
    }

    pub(crate) fn set_metadata(&mut self, metadata: Option<FileMetadata>) {
        self.metadata = metadata;
        self.job = Job::read(&self.status, self.metadata.as_ref());
    }

    pub(crate) fn set_waiting_power(&mut self, waiting: WaitingPower) -> bool {
        let is_new = self.waiting_power != waiting;

        self.waiting_power = waiting;
        is_new
    }

    pub(crate) fn measure_in(&mut self, units: Units) -> bool {
        mem::replace(&mut self.units, units) != units
    }

    pub(crate) fn forget(&mut self) -> Self {
        let blank = Self {
            klippy: self.klippy.clone(),
            units: self.units,
            ..Self::default()
        };

        mem::replace(self, blank)
    }

    pub(crate) fn replace(&mut self, status: StatusTree) {
        self.forget();
        self.status = status;
        self.read_all();
    }

    pub(crate) fn merge(&mut self, delta: StatusTree) {
        let changed: Vec<_> = delta.names().map(str::to_owned).collect();
        let reshapes = changed.iter().any(|name| {
            matches!(name.as_str(), objects::CONFIGFILE | objects::HEATERS) || !self.has(name)
        });

        self.status.merge(delta);

        if reshapes {
            self.read_all();
        } else {
            for object in &changed {
                self.read_object(object);
            }

            if changed.iter().any(|object| Job::depends_on(object)) {
                self.job = Job::read(&self.status, self.metadata.as_ref());
            }
        }
    }

    pub(crate) fn webhooks(&self) -> Option<Klippy> {
        let webhooks: Webhooks = self.status.read(objects::WEBHOOKS)?;

        Some(Klippy {
            state: webhooks.state,
            message: webhooks.state_message,
        })
    }

    pub(crate) fn readings(&self) -> Vec<(&str, Reading)> {
        let heaters = self
            .heaters
            .iter()
            .map(|heater| (heater.object.as_str(), heater.reading()));
        let sensors = self.sensors.iter().map(|sensor| {
            let output = self.fan(&sensor.object).map(|fan| fan.speed);

            (sensor.object.as_str(), sensor.reading(output))
        });

        heaters.chain(sensors).collect()
    }

    fn read_all(&mut self) {
        let status = &self.status;
        let sensors: Heaters = status.read(objects::HEATERS).unwrap_or_default();

        self.heaters = collect(status, Heater::is_one, Heater::read);
        self.sensors = collect(
            status,
            |object| Sensor::is_one(object, &sensors),
            Sensor::read,
        );
        self.fans = collect(status, Fan::is_one, Fan::read);
        self.pins = collect(status, Pin::is_one, Pin::read);
        self.lights = collect(status, Light::is_one, |status, object| {
            Light::read(status, object, &self.lights)
        });
        self.filament_sensors = collect(status, FilamentSensor::is_one, FilamentSensor::read);
        self.macros = collect(status, Macro::is_one, Macro::read);

        self.heaters
            .sort_by(|left, right| left.rank().cmp(&right.rank()));
        self.fans
            .sort_by(|left, right| left.rank().cmp(&right.rank()));
        self.macros
            .sort_by_cached_key(|known| known.name.to_lowercase());

        for object in [
            objects::TOOLHEAD,
            objects::GCODE_MOVE,
            objects::MOTION_REPORT,
            objects::BED_MESH,
            objects::CARTOGRAPHER,
            objects::MANUAL_PROBE,
            objects::EXCLUDE_OBJECT,
            objects::PAUSE_RESUME,
        ] {
            self.read_object(object);
        }

        self.job = Job::read(&self.status, self.metadata.as_ref());
    }

    fn read_object(&mut self, object: &str) {
        match object {
            objects::TOOLHEAD => self.toolhead = self.read(object),
            objects::GCODE_MOVE => self.gcode_move = self.read(object),
            objects::MOTION_REPORT => self.motion = self.read(object),
            objects::BED_MESH => self.bed_mesh = self.read(object),
            objects::CARTOGRAPHER => self.cartographer = self.read(object),
            objects::MANUAL_PROBE => self.manual_probe = self.read(object),
            objects::EXCLUDE_OBJECT => self.printed_objects = PrintedObject::all(&self.status),
            objects::PAUSE_RESUME => self.is_paused = self.read::<PauseResume>(object).is_paused,
            _ => self.read_listed(object),
        }
    }

    fn read_listed(&mut self, object: &str) {
        let status = &self.status;

        renew(
            &mut self.heaters,
            |known| known.object == object,
            || Heater::read(status, object),
        );
        renew(
            &mut self.sensors,
            |known| known.object == object,
            || Sensor::read(status, object),
        );
        renew(
            &mut self.fans,
            |known| known.object == object,
            || Fan::read(status, object),
        );
        renew(
            &mut self.pins,
            |known| known.object == object,
            || Pin::read(status, object),
        );

        let known_light = self.lights.iter().position(|light| light.object == object);

        if let Some(index) = known_light
            && let Some(fresh) = Light::read(status, object, &self.lights)
        {
            self.lights[index] = fresh;
        }

        renew(
            &mut self.filament_sensors,
            |known| known.object == object,
            || FilamentSensor::read(status, object),
        );
    }

    fn read<T: DeserializeOwned + Default>(&self, object: &str) -> T {
        self.status.read(object).unwrap_or_default()
    }
}

fn collect<T>(
    status: &StatusTree,
    is_one: impl Fn(&str) -> bool,
    read: impl Fn(&StatusTree, &str) -> Option<T>,
) -> Vec<T> {
    status
        .names()
        .filter(|object| is_one(object))
        .filter_map(|object| read(status, object))
        .collect()
}

fn renew<T>(known: &mut [T], is_it: impl Fn(&T) -> bool, read: impl Fn() -> Option<T>) {
    if let Some(entry) = known.iter_mut().find(|entry| is_it(entry))
        && let Some(fresh) = read()
    {
        *entry = fresh;
    }
}
