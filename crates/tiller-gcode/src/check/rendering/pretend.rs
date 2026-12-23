use std::{collections::BTreeMap, sync::Arc};

use minijinja::value::{Enumerator, Object, ObjectRepr, Serde, Value as Shown};
use serde_json::{Map, Value, json};

use super::{MACRO, variables_of};
use crate::check::limits::{Area, Limits, is_extruder};

const LETTERS: [&str; 4] = ["x", "y", "z", "e"];
const PRINTING_HEAT: f64 = 210.0;
const WARM_BED: f64 = 60.0;
const HEIGHT_TO_BEGIN_WITH: f64 = 10.0;
const SPEED_TO_BEGIN_WITH: f64 = 1500.0;
const SIZE_WHERE_UNKNOWN: f64 = 200.0;

#[derive(Debug)]
struct Coordinate([f64; 4]);

impl Object for Coordinate {
    fn repr(self: &Arc<Self>) -> ObjectRepr {
        ObjectRepr::Seq
    }

    fn get_value(self: &Arc<Self>, key: &Shown) -> Option<Shown> {
        let place = key.as_usize().or_else(|| {
            let letter = key.as_str()?;

            LETTERS.iter().position(|known| *known == letter)
        })?;

        self.0.get(place).copied().map(Shown::from)
    }

    fn enumerate(self: &Arc<Self>) -> Enumerator {
        Enumerator::Seq(self.0.len())
    }
}

pub fn printer(settings: &Value, literal: impl Fn(&str) -> Option<Shown>) -> Shown {
    let mut objects: BTreeMap<String, Shown> = BTreeMap::new();

    for (name, status) in always_there(settings) {
        objects.insert(name, Shown::from(Serde(&status)));
    }

    for (section, options) in settings.as_object().into_iter().flatten() {
        let status = if section.starts_with(MACRO) {
            Some(Shown::from_pairs(variables_of(options, &literal)))
        } else {
            of_a_section(section, options).map(|status| Shown::from(Serde(&status)))
        };

        if let Some(status) = status {
            objects.insert(section.clone(), status);
        }
    }

    let [toolhead, gcode_move] = the_head(settings);

    objects.insert("toolhead".to_owned(), toolhead);
    objects.insert("gcode_move".to_owned(), gcode_move);

    Shown::from_pairs(objects)
}

fn always_there(settings: &Value) -> Map<String, Value> {
    let heaters: Vec<&String> = settings
        .as_object()
        .into_iter()
        .flat_map(Map::keys)
        .filter(|name| {
            is_extruder(name) || *name == "heater_bed" || name.starts_with("heater_generic ")
        })
        .collect();

    let status = json!({
        "configfile": {
            "settings": settings,
            "config": settings,
            "save_config_pending": false,
            "warnings": [],
        },
        "heaters": {"available_heaters": heaters, "available_sensors": heaters},
        "idle_timeout": {"state": "Ready", "printing_time": 0.0},
        "print_stats": {
            "filename": "",
            "state": "standby",
            "message": "",
            "print_duration": 0.0,
            "total_duration": 0.0,
            "filament_used": 0.0,
            "info": {"total_layer": null, "current_layer": null},
        },
        "webhooks": {"state": "ready", "state_message": ""},
    });

    match status {
        Value::Object(status) => status,
        _ => Map::new(),
    }
}

fn of_a_section(section: &str, options: &Value) -> Option<Value> {
    if is_extruder(section) {
        return Some(json!({
            "temperature": PRINTING_HEAT,
            "target": PRINTING_HEAT,
            "power": 0.0,
            "can_extrude": true,
            "pressure_advance": options.get("pressure_advance").cloned().unwrap_or(json!(0.0)),
            "smooth_time": 0.04,
        }));
    }

    let kind = section.split(' ').next().unwrap_or(section);

    Some(match kind {
        "heater_bed" => json!({"temperature": WARM_BED, "target": WARM_BED, "power": 0.0}),

        "heater_generic" | "temperature_fan" => {
            json!({"temperature": 25.0, "target": 0.0, "power": 0.0, "speed": 0.0})
        }

        "temperature_sensor" => json!({"temperature": 25.0}),

        "fan" | "fan_generic" | "heater_fan" | "controller_fan" => {
            json!({"speed": 0.0, "rpm": null})
        }

        "output_pin" => json!({"value": 0.0}),

        "filament_switch_sensor" | "filament_motion_sensor" => {
            json!({"enabled": true, "filament_detected": true})
        }

        "bed_mesh" => json!({"profile_name": "", "profiles": {}}),
        "quad_gantry_level" | "z_tilt" => json!({"applied": true}),
        "probe" | "bltouch" => json!({"last_query": false, "last_z_result": 0.0}),
        "pause_resume" => json!({"is_paused": false}),
        "display_status" => json!({"progress": 0.0, "message": null}),

        "exclude_object" => {
            json!({"objects": [], "excluded_objects": [], "current_object": null})
        }

        "virtual_sdcard" => json!({
            "progress": 0.0,
            "is_active": false,
            "file_position": 0,
            "file_size": 0,
            "file_path": null,
        }),
        "firmware_retraction" => options.clone(),
        _ => return None,
    })
}

fn the_head(settings: &Value) -> [Shown; 2] {
    let limits = Limits::from_settings(settings);

    let [mut lowest, mut highest] = [
        [0.0; 4],
        [
            SIZE_WHERE_UNKNOWN,
            SIZE_WHERE_UNKNOWN,
            SIZE_WHERE_UNKNOWN,
            0.0,
        ],
    ];

    if let Some(limits) = &limits {
        let ends = match limits.area {
            Area::Rectangle([x, y]) => [Some(x), Some(y), Some(limits.height)],
            _ => [None, None, Some(limits.height)],
        };

        for (axis, ends) in ends.into_iter().enumerate() {
            if let Some(ends) = ends {
                lowest[axis] = ends.lowest.unwrap_or(lowest[axis]);
                highest[axis] = ends.highest.unwrap_or(highest[axis]);
            }
        }

        if let Area::Circle(radius) = limits.area {
            lowest[..2].fill(-radius);
            highest[..2].fill(radius);
        }
    }

    let middle = |axis: usize| f64::midpoint(lowest[axis], highest[axis]);
    let at = [middle(0), middle(1), HEIGHT_TO_BEGIN_WITH, 0.0];

    let coordinate = |place: [f64; 4]| Shown::from_object(Coordinate(place));

    let speed = limits.as_ref().and_then(|limits| limits.speed);
    let acceleration = limits.as_ref().and_then(|limits| limits.acceleration);

    let toolhead = [
        ("homed_axes", Shown::from("xyz")),
        ("axis_minimum", coordinate(lowest)),
        ("axis_maximum", coordinate(highest)),
        ("position", coordinate(at)),
        ("extruder", Shown::from("extruder")),
        ("max_velocity", speed.map_or(Shown::UNDEFINED, Shown::from)),
        (
            "max_accel",
            acceleration.map_or(Shown::UNDEFINED, Shown::from),
        ),
        ("print_time", Shown::from(0.0)),
        ("estimated_print_time", Shown::from(0.0)),
    ];

    let gcode_move = [
        ("position", coordinate(at)),
        ("gcode_position", coordinate(at)),
        ("homing_origin", coordinate([0.0; 4])),
        ("speed", Shown::from(SPEED_TO_BEGIN_WITH)),
        ("speed_factor", Shown::from(1.0)),
        ("extrude_factor", Shown::from(1.0)),
        ("absolute_coordinates", Shown::from(true)),
        ("absolute_extrude", Shown::from(true)),
    ];

    [Shown::from_pairs(toolhead), Shown::from_pairs(gcode_move)]
}
