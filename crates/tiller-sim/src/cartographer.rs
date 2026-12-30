use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use crate::refusal::Refusal;

pub const DEFAULT_MODEL: &str = "default";
pub const MAX_TOUCH_TEMPERATURE: i64 = 150;
pub const MAX_TOUCH_TEMPERATURE_EPSILON: f64 = 2.0;
pub const X_OFFSET: f64 = 0.0;
pub const Y_OFFSET: f64 = 21.1;
pub const TRAVEL_SPEED: f64 = 50.0;
pub const LIFT_SPEED: f64 = 5.0;
pub const ZERO_REFERENCE_POSITION: [f64; 2] = [117.5, 117.5];

pub const DEFAULT_TOUCH_SAMPLES: u32 = 3;
pub const DEFAULT_TOUCH_MAX_SAMPLES: u32 = 10;
pub const DEFAULT_TOUCH_MAX_NOISY_SAMPLES: u32 = 2;
pub const DEFAULT_TOUCH_SAMPLE_RANGE: f64 = 0.010;
pub const DEFAULT_TOUCH_RETRACT_DISTANCE: f64 = 2.0;
pub const DEFAULT_TOUCH_SPEED: f64 = 2.0;
pub const DEFAULT_TOUCH_START: u32 = 500;
pub const DEFAULT_TOUCH_MAX: u32 = 5000;
pub const DEFAULT_TOUCH_VERIFICATION_SAMPLES: u32 = 10;
pub const DEFAULT_TOUCH_Z_OFFSET: f64 = -0.05;

pub const SCAN_SWEEP_HIGH_Z: f64 = 5.5;
pub const SCAN_SWEEP_LOW_Z: f64 = 0.1;
pub const SCAN_SWEEP_END_Z: f64 = 5.0;
pub const SCAN_SWEEP_SPEED: f64 = 1.0;
pub const SCAN_SWEEP_DWELL: f64 = 0.25;
pub const FORCE_HOME_Z_OFFSET: f64 = 10.0;
pub const TOUCH_HOME_Z_HOP: f64 = 2.0;

const SOFTWARE_VERSION: &str = "1.11.0";
const MCU_VERSION: &str = "CARTOGRAPHER V3 5.1.0";

pub type ScanModels = BTreeMap<String, ScanModel>;
pub type TouchModels = BTreeMap<String, TouchModel>;

#[derive(Clone, Debug, PartialEq)]
pub struct ScanModel {
    pub coefficients: [f64; 10],
    pub domain: [f64; 2],
    pub z_offset: f64,
    pub reference_temperature: f64,
}

impl Default for ScanModel {
    fn default() -> Self {
        Self {
            coefficients: [1.412, -0.023, 0.004, -0.001, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            domain: [3.1e-7, 3.6e-7],
            z_offset: 0.0,
            reference_temperature: 32.5,
        }
    }
}

impl ScanModel {
    pub fn options(&self) -> Value {
        json!({
            "coefficients": self.coefficients,
            "domain": self.domain,
            "z_offset": self.z_offset,
            "reference_temperature": self.reference_temperature,
            "software_version": SOFTWARE_VERSION,
            "mcu_version": MCU_VERSION
        })
    }

    pub fn written_options(&self) -> Value {
        let coefficients: Vec<String> = self.coefficients.iter().map(ToString::to_string).collect();
        let domain: Vec<String> = self.domain.iter().map(ToString::to_string).collect();

        json!({
            "coefficients": coefficients.join(","),
            "domain": domain.join(","),
            "z_offset": format!("{:.3}", self.z_offset),
            "reference_temperature": format!("{:.2}", self.reference_temperature),
            "software_version": SOFTWARE_VERSION,
            "mcu_version": MCU_VERSION
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TouchModel {
    pub threshold: u32,
    pub speed: f64,
    pub z_offset: f64,
    pub samples: u32,
    pub sample_range: f64,
}

impl TouchModel {
    pub fn options(self) -> Value {
        json!({
            "threshold": self.threshold,
            "speed": self.speed,
            "z_offset": self.z_offset,
            "samples": self.samples,
            "sample_range": self.sample_range,
            "software_version": SOFTWARE_VERSION,
            "mcu_version": MCU_VERSION
        })
    }

    pub fn written_options(self) -> Value {
        json!({
            "threshold": self.threshold.to_string(),
            "speed": format_speed(self.speed),
            "z_offset": format!("{:.3}", self.z_offset),
            "samples": self.samples.to_string(),
            "sample_range": format!("{:.4}", self.sample_range),
            "software_version": SOFTWARE_VERSION,
            "mcu_version": MCU_VERSION
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TouchCalibration {
    pub model: String,
    pub speed: f64,
    pub start: u32,
    pub max: u32,
    pub samples: u32,
    pub sample_range: f64,
    pub max_verify_range: f64,
    pub verification_samples: u32,
    pub z_was_homed: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Cartographer {
    scan_models: ScanModels,
    touch_models: TouchModels,
    current_scan: Option<String>,
    current_touch: Option<String>,
    last_scan_z: Option<f64>,
    last_touch_z: Option<f64>,
    touch_fails: bool,
}

impl Cartographer {
    pub fn new(scan_models: &ScanModels, touch_models: &TouchModels, touch_fails: bool) -> Self {
        Self {
            scan_models: scan_models.clone(),
            touch_models: touch_models.clone(),
            current_scan: scan_models
                .contains_key(DEFAULT_MODEL)
                .then(|| DEFAULT_MODEL.to_owned()),
            current_touch: touch_models
                .contains_key(DEFAULT_MODEL)
                .then(|| DEFAULT_MODEL.to_owned()),
            last_scan_z: None,
            last_touch_z: None,
            touch_fails,
        }
    }

    pub fn scan_models(&self) -> &ScanModels {
        &self.scan_models
    }

    pub fn touch_models(&self) -> &TouchModels {
        &self.touch_models
    }

    pub fn has_scan_model(&self) -> bool {
        self.current_scan.is_some()
    }

    pub fn has_touch_model(&self) -> bool {
        self.current_touch.is_some()
    }

    pub fn set_touch_fails(&mut self, fails: bool) {
        self.touch_fails = fails;
    }

    pub fn touch_fails(&self) -> bool {
        self.touch_fails
    }

    pub fn save_scan_model(&mut self, name: &str, model: ScanModel) {
        self.scan_models.insert(name.to_owned(), model);
        self.current_scan = Some(name.to_owned());
    }

    pub fn save_touch_model(&mut self, name: &str, model: TouchModel) {
        self.touch_models.insert(name.to_owned(), model);
        self.current_touch = Some(name.to_owned());
    }

    pub fn load_scan_model(&mut self, name: &str) -> Result<(), Refusal> {
        if !self.scan_models.contains_key(name) {
            return Err(Refusal::CartographerModelNotFound {
                kind: "Scan",
                name: name.to_owned(),
            });
        }

        self.current_scan = Some(name.to_owned());
        Ok(())
    }

    pub fn load_touch_model(&mut self, name: &str) -> Result<(), Refusal> {
        if !self.touch_models.contains_key(name) {
            return Err(Refusal::CartographerModelNotFound {
                kind: "Touch",
                name: name.to_owned(),
            });
        }

        self.current_touch = Some(name.to_owned());
        Ok(())
    }

    pub fn remove_scan_model(&mut self, name: &str) {
        self.scan_models.remove(name);
    }

    pub fn remove_touch_model(&mut self, name: &str) {
        self.touch_models.remove(name);
    }

    pub fn set_last_touch_z(&mut self, z: f64) {
        self.last_touch_z = Some((z * 1_000_000.0).round() / 1_000_000.0);
    }

    pub fn scan_names(&self) -> String {
        join_names(&self.scan_models)
    }

    pub fn touch_names(&self) -> String {
        join_names(&self.touch_models)
    }

    pub fn status(&self) -> Value {
        json!({
            "scan": {
                "current_model": self.current_scan.as_deref().unwrap_or("none"),
                "models": self.scan_names(),
                "last_z_result": self.last_scan_z
            },
            "touch": {
                "current_model": self.current_touch.as_deref().unwrap_or("none"),
                "models": self.touch_names(),
                "last_z_result": self.last_touch_z
            },
            "mcu": {
                "last_sample": null,
                "constants": null
            }
        })
    }
}

pub fn scan_model_section(name: &str) -> String {
    format!("cartographer scan_model {name}")
}

pub fn touch_model_section(name: &str) -> String {
    format!("cartographer touch_model {name}")
}

pub fn format_speed(speed: f64) -> String {
    let text = format!("{speed:.4}");
    let trimmed = text.trim_end_matches('0').trim_end_matches('.');

    if trimmed == "-0" {
        "0".to_owned()
    } else {
        trimmed.to_owned()
    }
}

pub fn format_distance(distance_mm: f64) -> String {
    let rounded = (distance_mm * 1000.0).ceil() / 1000.0;

    format!("{rounded:.3}")
}

pub fn next_step(threshold: u32) -> u32 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let step = (f64::from(threshold) * 0.20) as u32;

    step.clamp(50, 1000)
}

pub fn suggested_next_max(max: u32) -> u32 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let next = (f64::from(max) * 1.5) as u32;

    next
}

pub fn config_sections(sections: &mut Map<String, Value>) {
    sections.remove("probe");
    sections.insert(
        "cartographer".to_owned(),
        json!({
            "mcu": "cartographer",
            "x_offset": X_OFFSET,
            "y_offset": Y_OFFSET,
            "travel_speed": TRAVEL_SPEED,
            "lift_speed": LIFT_SPEED
        }),
    );
    sections.insert(
        "cartographer scan".to_owned(),
        json!({
            "samples": 20,
            "probe_speed": 5.0,
            "mesh_runs": 1,
            "mesh_height": 3.0
        }),
    );
    sections.insert(
        "cartographer touch".to_owned(),
        json!({
            "samples": DEFAULT_TOUCH_SAMPLES,
            "max_samples": DEFAULT_TOUCH_MAX_SAMPLES,
            "max_noisy_samples": DEFAULT_TOUCH_MAX_NOISY_SAMPLES,
            "unsafe_max_touch_temperature": MAX_TOUCH_TEMPERATURE,
            "retract_distance": DEFAULT_TOUCH_RETRACT_DISTANCE,
            "sample_range": DEFAULT_TOUCH_SAMPLE_RANGE
        }),
    );

    if let Some(Value::Object(bed_mesh)) = sections.get_mut("bed_mesh") {
        bed_mesh.insert(
            "zero_reference_position".to_owned(),
            json!(ZERO_REFERENCE_POSITION),
        );
    }
}

fn join_names<V>(models: &BTreeMap<String, V>) -> String {
    models.keys().cloned().collect::<Vec<_>>().join(", ")
}
