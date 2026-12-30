use std::{path::PathBuf, time::Duration};

use crate::{
    cartographer::{ScanModels, TouchModels},
    config_on_disk::ConfigOnDisk,
    include::IncludedMacro,
    mesh::{Dent, Profiles, factory_profiles},
    toolhead::{ENDSTOPS, MAX_EXTRUDE_ONLY_DISTANCE},
};

pub const AMBIENT: f64 = 22.0;
pub const SENSOR_PERIOD: Duration = Duration::from_millis(250);

pub const EXTRUDER_ELEMENT: Element = Element {
    gain: 5.0,
    loss: 0.01,
};
pub const BED_ELEMENT: Element = Element {
    gain: 1.2,
    loss: 0.005,
};

const CHAMBER_FROM_BED: f64 = 0.000_4;
const CHAMBER_LOSS: f64 = 0.002;

#[derive(Clone, Copy, Debug)]
pub struct Element {
    gain: f64,
    loss: f64,
}

impl Element {
    pub fn power_to_hold(self, temperature: f64) -> f64 {
        self.loss * (temperature - AMBIENT) / self.gain
    }

    fn slope(self, temperature: f64, power: f64) -> f64 {
        self.gain * power - self.loss * (temperature - AMBIENT)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Powers {
    pub extruder: f64,
    pub bed: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Saved {
    pub meshes: Profiles,
    pub endstops: [f64; 3],
    pub scan_models: ScanModels,
    pub touch_models: TouchModels,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SimProbe {
    #[default]
    Ordinary,
    Cartographer,
    None,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TouchOutcome {
    #[default]
    FindsThreshold,
    NoThreshold,
}

#[derive(Clone, Debug)]
pub struct Plant {
    pub extruder: f64,
    pub bed: f64,
    pub chamber: f64,
    pub has_filament: bool,
    pub is_mcu_halted: bool,
    pub saved: Saved,
    pub dent: Option<Dent>,
    pub is_config_protected: bool,
    pub included: Vec<IncludedMacro>,
    pub config_file: Option<PathBuf>,
    pub on_disk: ConfigOnDisk,
    pub longest_extrusion: f64,
    pub mesh_radius: Option<f64>,
    pub probe: SimProbe,
    pub touch_outcome: TouchOutcome,
}

impl Plant {
    pub fn spend_sensor_period(&mut self, powers: Powers) {
        let seconds = SENSOR_PERIOD.as_secs_f64();
        let chamber_slope =
            CHAMBER_FROM_BED * (self.bed - self.chamber) - CHAMBER_LOSS * (self.chamber - AMBIENT);

        self.extruder += EXTRUDER_ELEMENT.slope(self.extruder, powers.extruder) * seconds;
        self.bed += BED_ELEMENT.slope(self.bed, powers.bed) * seconds;
        self.chamber += chamber_slope * seconds;
    }
}

impl Default for Plant {
    fn default() -> Self {
        Self {
            extruder: AMBIENT,
            bed: AMBIENT,
            chamber: AMBIENT,
            has_filament: true,
            is_mcu_halted: false,
            saved: Saved {
                meshes: factory_profiles(),
                endstops: ENDSTOPS,
                scan_models: ScanModels::new(),
                touch_models: TouchModels::new(),
            },
            dent: None,
            is_config_protected: false,
            included: Vec::new(),
            config_file: None,
            on_disk: ConfigOnDisk::default(),
            longest_extrusion: MAX_EXTRUDE_ONLY_DISTANCE,
            mesh_radius: None,
            probe: SimProbe::Ordinary,
            touch_outcome: TouchOutcome::FindsThreshold,
        }
    }
}
