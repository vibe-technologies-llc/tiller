use serde_json::{Map, Value, json};

use super::Klippy;
use crate::{
    heater::rounded,
    include::OBJECT_PREFIX,
    led::LED_OBJECT,
    manual_probe::{ActiveManualProbe, inactive_status},
    plant::SimProbe,
    sight::Edition,
    toolhead::{AXIS_MAXIMUM, AXIS_MINIMUM},
    version::SOFTWARE_VERSION,
};

const EARLY_OBJECTS: [&str; 3] = ["gcode", "webhooks", "configfile"];

const CONFIGURED_OBJECTS: [&str; 27] = [
    "mcu",
    "heaters",
    "heater_bed",
    "temperature_sensor chamber",
    "fan",
    "fan_generic exhaust",
    "heater_fan hotend_fan",
    "output_pin caselight",
    "output_pin supply",
    LED_OBJECT,
    "filament_switch_sensor runout",
    "gcode_move",
    "print_stats",
    "virtual_sdcard",
    "pause_resume",
    "display_status",
    "exclude_object",
    "probe",
    "bed_mesh",
    "manual_probe",
    "stepper_enable",
    "motion_report",
    "query_endstops",
    "idle_timeout",
    "system_stats",
    "toolhead",
    "extruder",
];

const STEPPERS: [&str; 4] = ["stepper_x", "stepper_y", "stepper_z", "extruder"];

const LOAD_AVERAGE: f64 = 0.21;
const AVAILABLE_MEMORY_KIB: u64 = 2_861_404;
const PROCESSOR_SHARE: f64 = 0.02;

impl Klippy {
    pub fn object_names(&self) -> Vec<String> {
        let mut names: Vec<String> = EARLY_OBJECTS.map(str::to_owned).to_vec();

        if self.has_loaded() {
            names.extend(
                CONFIGURED_OBJECTS
                    .into_iter()
                    .filter(|name| {
                        !self.absent.contains(name)
                            && (*name != "probe" || self.probe != SimProbe::None)
                    })
                    .map(str::to_owned),
            );

            if self.probe == SimProbe::Cartographer {
                names.push("cartographer".to_owned());
            }

            names.extend(self.macros.sections().map(|(name, _)| name));
        }

        names
    }

    pub fn object(&self, name: &str) -> Option<Value> {
        match name {
            "gcode" => Some(self.command_status()),

            "webhooks" => Some(json!({
                "state": self.state,
                "state_message": self.message
            })),

            "configfile" => Some(self.config.status()),
            _ if self.has_loaded() && !self.absent.contains(&name) => self.configured_object(name),
            _ => None,
        }
    }

    pub fn edition(&self, name: &str) -> Option<Edition> {
        let changes = match name {
            "gcode" | "mcu" | "heaters" => 0,
            "configfile" => self.config.changes(),
            "bed_mesh" => self.mesh.changes(),
            "cartographer" if self.probe == SimProbe::Cartographer => self.cartographer.changes(),
            _ if name.starts_with(OBJECT_PREFIX) => self.macros.changes(),
            _ => return None,
        };

        Some(Edition {
            state: self.state,
            changes,
        })
    }

    fn configured_object(&self, name: &str) -> Option<Value> {
        let status = match name {
            "mcu" => mcu_status(),
            "heaters" => heaters_status(),
            "heater_bed" => self.bed.status(),
            "extruder" => self.extruder_status(),
            "temperature_sensor chamber" => self.chamber.status(),
            "fan" => fan_status(self.outputs.fan),
            "fan_generic exhaust" => fan_status(self.outputs.exhaust),
            "heater_fan hotend_fan" => fan_status(self.outputs.hotend_fan),
            "output_pin caselight" => json!({"value": self.outputs.caselight}),
            "output_pin supply" => json!({"value": self.outputs.supply}),
            LED_OBJECT => self.led.status(),

            "filament_switch_sensor runout" => json!({
                "filament_detected": self.runout.has_filament,
                "enabled": self.runout.is_enabled
            }),

            "toolhead" => self.toolhead_status(),
            "motion_report" => self.motion_status(),
            "gcode_move" => self.moves.status(),
            "stepper_enable" => self.steppers_status(),
            "query_endstops" => json!({"last_query": self.endstops}),
            "print_stats" => self.stats.status(self.now),
            "virtual_sdcard" => self.sd.status(),
            "pause_resume" => json!({"is_paused": self.pauses.is_paused}),
            "display_status" => self.display.status(self.sd.progress()),
            "exclude_object" => self.exclusion.status(),

            "probe" if self.probe != SimProbe::None => {
                json!({"name": "probe", "last_query": false, "last_z_result": 0.0})
            }

            "bed_mesh" => self.mesh.status(),
            "cartographer" if self.probe == SimProbe::Cartographer => self.cartographer.status(),
            "manual_probe" => self
                .manual_probe
                .as_ref()
                .map_or_else(inactive_status, ActiveManualProbe::status),
            "idle_timeout" => self.idle.status(self.now),
            "system_stats" => self.system_status(),

            _ => self.macros.status(name)?,
        };

        Some(status)
    }

    fn extruder_status(&self) -> Value {
        let mut status = self.extruder.status();

        if let Value::Object(fields) = &mut status {
            fields.extend(Map::from_iter([
                ("can_extrude".to_owned(), json!(self.can_extrude())),
                (
                    "pressure_advance".to_owned(),
                    json!(self.toolhead.pressure_advance.advance),
                ),
                (
                    "smooth_time".to_owned(),
                    json!(self.toolhead.pressure_advance.smooth_time),
                ),
                ("motion_queue".to_owned(), json!("extruder")),
            ]));
        }

        status
    }

    fn toolhead_status(&self) -> Value {
        let print_time = self.now + self.toolhead.motion.remaining();
        let limits = self.toolhead.limits;

        json!({
            "homed_axes": self.toolhead.homed_axes(),
            "axis_minimum": AXIS_MINIMUM,
            "axis_maximum": AXIS_MAXIMUM,
            "print_time": print_time.as_secs_f64(),
            "stalls": 0,
            "estimated_print_time": self.now.as_secs_f64(),
            "extruder": "extruder",
            "position": self.toolhead.commanded(),
            "max_velocity": limits.max_velocity,
            "max_accel": limits.max_accel,
            "minimum_cruise_ratio": limits.minimum_cruise_ratio,
            "square_corner_velocity": limits.square_corner_velocity,
            "extra_axes": {"extruder": 3}
        })
    }

    fn motion_status(&self) -> Value {
        let velocity = self.toolhead.motion.velocity();

        json!({
            "live_position": self.toolhead.motion.position(),
            "live_velocity": velocity.toolhead,
            "live_extruder_velocity": velocity.extruder,
            "steppers": ["extruder", "stepper_x", "stepper_y", "stepper_z"],
            "trapq": ["extruder", "toolhead"]
        })
    }

    fn steppers_status(&self) -> Value {
        let steppers: Map<String, Value> = STEPPERS
            .into_iter()
            .zip(self.toolhead.is_enabled())
            .map(|(name, is_enabled)| (name.to_owned(), json!(is_enabled)))
            .collect();

        json!({"steppers": steppers})
    }

    fn system_status(&self) -> Value {
        let seconds = self.now.as_secs_f64().floor();

        json!({
            "sysload": LOAD_AVERAGE,
            "cputime": rounded(seconds * PROCESSOR_SHARE, 3),
            "memavail": AVAILABLE_MEMORY_KIB
        })
    }
}

fn fan_status(speed: f64) -> Value {
    json!({"speed": speed, "rpm": null})
}

fn heaters_status() -> Value {
    json!({
        "available_heaters": ["heater_bed", "extruder"],
        "available_sensors": ["heater_bed", "temperature_sensor chamber", "extruder"],
        "available_monitors": []
    })
}

fn mcu_status() -> Value {
    json!({
        "mcu_version": SOFTWARE_VERSION,
        "mcu_build_versions": "gcc: (15:13.2.rel1-2) 13.2.1 20231009 binutils: (2.42-1ubuntu1+23) 2.42",
        "mcu_constants": {
            "MCU": "stm32h723xx",
            "CLOCK_FREQ": 520_000_000,
            "ADC_MAX": 4095,
            "STATS_SUMSQ_BASE": 256
        },
        "mcu_kconfig": null,
        "last_stats": {
            "mcu_awake": 0.004,
            "mcu_task_avg": 0.000_006,
            "mcu_task_stddev": 0.000_008,
            "bytes_write": 24_310,
            "bytes_read": 61_822,
            "bytes_retransmit": 9,
            "bytes_invalid": 0,
            "send_seq": 1024,
            "receive_seq": 1024,
            "retransmit_seq": 2,
            "srtt": 0.001,
            "rttvar": 0.0,
            "rto": 0.025,
            "ready_bytes": 0,
            "upcoming_bytes": 0,
            "freq": 520_004_118
        }
    })
}
