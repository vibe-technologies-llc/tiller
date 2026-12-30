use std::{collections::BTreeMap, path::Path};

use serde_json::{Map, Value, json};

use crate::{
    cartographer,
    heater::{COLDEST, COLDEST_EXTRUSION, HOTTEST_BED, HOTTEST_EXTRUDER},
    idle::IDLE_TIMEOUT,
    led::{CHAIN_COUNT, LED_OBJECT},
    macros::Macros,
    mesh::{ADAPTIVE_MARGIN, MESH_MAXIMUM, MESH_MINIMUM, POINTS_BETWEEN_PROBES, PROBES_PER_AXIS},
    plant::{Saved, SimProbe},
    toolhead::{
        AXIS_MAXIMUM, AXIS_MINIMUM, HOMING_SPEEDS, MAX_ACCEL, MAX_EXTRUDE_ONLY_VELOCITY,
        MAX_VELOCITY, MAX_Z_VELOCITY, MINIMUM_CRUISE_RATIO, PRESSURE_ADVANCE, SMOOTH_TIME,
        SQUARE_CORNER_VELOCITY,
    },
};

#[derive(Clone, Debug)]
pub struct ConfigFile {
    raw: Value,
    settings: Value,
    pending: BTreeMap<String, Option<Value>>,
}

impl ConfigFile {
    pub fn new(
        gcodes: &Path,
        saved: &Saved,
        longest_extrusion: f64,
        mesh_radius: Option<f64>,
        probe: SimProbe,
        macros: &Macros,
    ) -> Self {
        let mut sections = sections(gcodes, saved.endstops, longest_extrusion, mesh_radius);

        match probe {
            SimProbe::Ordinary => {}

            SimProbe::Cartographer => cartographer::config_sections(&mut sections),

            SimProbe::None => {
                sections.remove("probe");
            }
        }

        for (name, options) in macros.sections() {
            sections.insert(name, options);
        }

        let mut raw: Map<String, Value> = sections
            .iter()
            .map(|(name, options)| (name.clone(), as_written(options)))
            .collect();
        let mut settings: Map<String, Value> = sections
            .into_iter()
            .map(|(name, options)| (name.to_lowercase(), options))
            .collect();

        for (profile, surface) in &saved.meshes {
            let name = mesh_section(profile);

            settings.insert(name.to_lowercase(), surface.options());
            raw.insert(name, surface.written_options());
        }

        if probe == SimProbe::Cartographer {
            for (model_name, model) in &saved.scan_models {
                let name = cartographer::scan_model_section(model_name);

                settings.insert(name.to_lowercase(), model.options());
                raw.insert(name, model.written_options());
            }

            for (model_name, model) in &saved.touch_models {
                let name = cartographer::touch_model_section(model_name);

                settings.insert(name.to_lowercase(), model.options());
                raw.insert(name, model.written_options());
            }
        }

        Self {
            raw: Value::Object(raw),
            settings: Value::Object(settings),
            pending: BTreeMap::new(),
        }
    }

    pub fn unread() -> Self {
        Self {
            raw: json!({}),
            settings: json!({}),
            pending: BTreeMap::new(),
        }
    }

    pub fn without(mut self, sections: &[&str]) -> Self {
        for known in [&mut self.raw, &mut self.settings] {
            if let Value::Object(known) = known {
                known.retain(|name, _| !sections.contains(&name.as_str()));
            }
        }

        self
    }

    pub fn change(&mut self, section: String, options: Option<Value>) {
        self.pending.insert(section, options);
    }

    pub fn status(&self) -> Value {
        json!({
            "config": self.raw,
            "settings": self.settings,
            "warnings": [],
            "save_config_pending": !self.pending.is_empty(),
            "save_config_pending_items": self.pending
        })
    }
}

pub const Z_STEPPER: &str = "stepper_z";
pub const POSITION_OF_THE_ENDSTOP: &str = "position_endstop";

pub fn mesh_section(profile: &str) -> String {
    format!("bed_mesh {profile}")
}

fn sections(
    gcodes: &Path,
    endstops: [f64; 3],
    longest_extrusion: f64,
    mesh_radius: Option<f64>,
) -> Map<String, Value> {
    let sections = json!({
        "printer": {
            "kinematics": "corexy",
            "max_velocity": MAX_VELOCITY,
            "max_accel": MAX_ACCEL,
            "max_z_velocity": MAX_Z_VELOCITY,
            "minimum_cruise_ratio": MINIMUM_CRUISE_RATIO,
            "square_corner_velocity": SQUARE_CORNER_VELOCITY
        },
        "mcu": {"serial": "/dev/serial/by-id/usb-Klipper_simulated-if00"},
        "stepper_x": stepper(0, endstops),
        "stepper_y": stepper(1, endstops),
        "stepper_z": stepper(2, endstops),
        "extruder": {
            "nozzle_diameter": 0.4,
            "filament_diameter": 1.75,
            "min_temp": COLDEST,
            "max_temp": HOTTEST_EXTRUDER,
            "min_extrude_temp": COLDEST_EXTRUSION,
            "max_power": 1.0,
            "max_extrude_only_distance": longest_extrusion,
            "max_extrude_only_velocity": MAX_EXTRUDE_ONLY_VELOCITY,
            "pressure_advance": PRESSURE_ADVANCE,
            "pressure_advance_smooth_time": SMOOTH_TIME,
            "control": "pid",
            "sensor_type": "ATC Semitec 104GT-2"
        },
        "heater_bed": {
            "min_temp": COLDEST,
            "max_temp": HOTTEST_BED,
            "max_power": 1.0,
            "control": "pid",
            "sensor_type": "Generic 3950"
        },
        "temperature_sensor chamber": {
            "sensor_type": "Generic 3950",
            "min_temp": COLDEST,
            "max_temp": 100.0
        },
        "fan": {"pin": "PA8", "max_power": 1.0, "off_below": 0.0},
        "fan_generic exhaust": {"pin": "PA9", "max_power": 1.0, "off_below": 0.0},
        "heater_fan hotend_fan": {
            "pin": "PA10",
            "heater": ["extruder"],
            "heater_temp": 50.0,
            "fan_speed": 1.0,
            "max_power": 1.0,
            "off_below": 0.0
        },
        "output_pin caselight": {"pin": "PB1", "pwm": true, "scale": 1.0, "value": 0.0},
        "output_pin supply": {"pin": "PB2", "pwm": false, "value": 0.0},
        LED_OBJECT: {
            "pin": "PB0",
            "chain_count": CHAIN_COUNT,
            "color_order": ["GRB"],
            "initial_red": 0.0,
            "initial_green": 0.0,
            "initial_blue": 0.0,
            "initial_white": 0.0
        },
        "respond": {"default_type": "echo", "default_prefix": "echo:"},
        "filament_switch_sensor runout": {
            "switch_pin": "^PC1",
            "pause_on_runout": true,
            "pause_delay": 0.5,
            "event_delay": 3.0
        },
        "virtual_sdcard": {"path": gcodes.display().to_string()},
        "pause_resume": {"recover_velocity": 50.0},
        "display_status": {},
        "exclude_object": {},
        "idle_timeout": {"timeout": IDLE_TIMEOUT.as_secs_f64()},
        "probe": {
            "pin": "PC2",
            "x_offset": 0.0,
            "y_offset": 0.0,
            "z_offset": 1.5,
            "samples": 1
        },
        "bed_mesh": {
            "speed": 50.0,
            "horizontal_move_z": 5.0,
            "mesh_min": MESH_MINIMUM,
            "mesh_max": MESH_MAXIMUM,
            "probe_count": [PROBES_PER_AXIS, PROBES_PER_AXIS],
            "mesh_pps": [POINTS_BETWEEN_PROBES, POINTS_BETWEEN_PROBES],
            "algorithm": "bicubic",
            "adaptive_margin": ADAPTIVE_MARGIN
        }
    });

    let mut sections = match sections {
        Value::Object(sections) => sections,
        _ => Map::new(),
    };

    if let Some(radius) = mesh_radius
        && let Some(Value::Object(bed_mesh)) = sections.get_mut("bed_mesh")
    {
        bed_mesh.insert("mesh_radius".to_owned(), json!(radius));
    }

    sections
}

fn stepper(axis: usize, endstops: [f64; 3]) -> Value {
    json!({
        "position_min": AXIS_MINIMUM[axis],
        "position_max": AXIS_MAXIMUM[axis],
        "position_endstop": endstops[axis],
        "homing_speed": HOMING_SPEEDS[axis]
    })
}

fn as_written(options: &Value) -> Value {
    options.as_object().map_or(Value::Null, |options| {
        options
            .iter()
            .map(|(option, value)| (option.clone(), Value::String(text_of(value))))
            .collect()
    })
}

fn text_of(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Bool(true) => "True".to_owned(),
        Value::Bool(false) => "False".to_owned(),

        Value::Array(items) => {
            let items: Vec<String> = items.iter().map(text_of).collect();

            items.join(", ")
        }

        other => other.to_string(),
    }
}
