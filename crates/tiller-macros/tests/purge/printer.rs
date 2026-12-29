use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use crate::bed_mesh::MeshSection;

const FILE_SIZE: u64 = 48_213;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub minimum: [f64; 2],
    pub maximum: [f64; 2],
}

impl Rect {
    pub fn new(minimum: [f64; 2], maximum: [f64; 2]) -> Self {
        Self { minimum, maximum }
    }

    pub fn around(points: impl IntoIterator<Item = [f64; 2]>) -> Self {
        points.into_iter().fold(
            Self::new([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]),
            |rect, point| Self {
                minimum: [rect.minimum[0].min(point[0]), rect.minimum[1].min(point[1])],
                maximum: [rect.maximum[0].max(point[0]), rect.maximum[1].max(point[1])],
            },
        )
    }

    pub fn corners(&self) -> [[f64; 2]; 4] {
        let Self { minimum, maximum } = *self;

        [
            minimum,
            [maximum[0], minimum[1]],
            maximum,
            [minimum[0], maximum[1]],
        ]
    }

    pub fn grown(&self, reaches: [f64; 4]) -> Self {
        let [left, front, right, back] = reaches;

        Self::new(
            [self.minimum[0] - left, self.minimum[1] - front],
            [self.maximum[0] + right, self.maximum[1] + back],
        )
    }

    pub fn contains(&self, point: [f64; 2], slack: f64) -> bool {
        (0..2).all(|axis| {
            (self.minimum[axis] - slack..=self.maximum[axis] + slack).contains(&point[axis])
        })
    }

    pub fn gap_to(&self, other: &Self) -> f64 {
        (0..2)
            .flat_map(|axis| {
                [
                    other.minimum[axis] - self.maximum[axis],
                    self.minimum[axis] - other.maximum[axis],
                ]
            })
            .fold(f64::NEG_INFINITY, f64::max)
    }
}

#[derive(Clone, Debug)]
pub struct Tool {
    pub name: &'static str,
    pub nozzle: f64,
    pub filament: f64,
    pub max_cross_section: f64,
    pub longest_push: f64,
    pub can_extrude: bool,
    pub temperature: f64,
    pub target: f64,
}

impl Tool {
    pub fn with_nozzle(name: &'static str, nozzle: f64) -> Self {
        Self {
            name,
            nozzle,
            filament: 1.75,
            max_cross_section: 4.0 * nozzle * nozzle,
            longest_push: 50.0,
            can_extrude: true,
            temperature: 200.0,
            target: 200.0,
        }
    }

    pub fn filament_area(&self) -> f64 {
        std::f64::consts::PI * (self.filament / 2.0).powi(2)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct GcodeState {
    pub position: [f64; 4],
    pub base: [f64; 4],
    pub absolute_coordinates: bool,
    pub absolute_extrude: bool,
    pub speed: f64,
    pub speed_factor: f64,
    pub extrude_factor: f64,
}

impl GcodeState {
    pub fn gcode_position(&self) -> [f64; 4] {
        let mut position: [f64; 4] =
            std::array::from_fn(|axis| self.position[axis] - self.base[axis]);

        position[3] /= self.extrude_factor;
        position
    }
}

#[derive(Clone, Debug)]
pub struct Printer {
    pub kinematics: &'static str,
    pub axis_minimum: [f64; 3],
    pub axis_maximum: [f64; 3],
    pub cone_start_z: Option<f64>,
    pub homed_axes: &'static str,
    pub active_tool: &'static str,
    pub tools: Vec<Tool>,
    pub gcode: GcodeState,
    pub objects: Option<Value>,
    pub excluded: Vec<String>,
    pub filename: Option<String>,
    pub file_size: u64,
    pub file_position: u64,
    pub job: &'static str,
    pub mesh: Option<MeshSection>,
    pub extras: Map<String, Value>,
    pub extra_settings: Map<String, Value>,
}

impl Printer {
    pub fn cartesian(width: f64, depth: f64) -> Self {
        Self {
            kinematics: "cartesian",
            axis_minimum: [0.0, 0.0, -2.0],
            axis_maximum: [width, depth, 250.0],
            cone_start_z: None,
            homed_axes: "xyz",
            active_tool: "extruder",
            tools: vec![Tool::with_nozzle("extruder", 0.4)],
            gcode: GcodeState {
                position: [width / 2.0, depth / 2.0, 10.0, 0.0],
                base: [0.0; 4],
                absolute_coordinates: true,
                absolute_extrude: true,
                speed: 25.0,
                speed_factor: 1.0 / 60.0,
                extrude_factor: 1.0,
            },
            objects: None,
            excluded: Vec::new(),
            filename: Some("plates/benchy.gcode".to_owned()),
            file_size: FILE_SIZE,
            file_position: 1200,
            job: "printing",
            mesh: None,
            extras: Map::new(),
            extra_settings: Map::new(),
        }
    }

    pub fn delta(radius: f64) -> Self {
        let mut printer = Self::cartesian(0.0, 0.0);

        printer.kinematics = "delta";
        printer.axis_minimum = [-radius, -radius, -2.0];
        printer.axis_maximum = [radius, radius, 300.0];
        printer.cone_start_z = Some(220.0);
        printer.gcode.position = [0.0, 0.0, 300.0, 0.0];
        printer
    }

    pub fn with_parts(mut self, parts: &[Rect]) -> Self {
        let objects: Vec<Value> = parts
            .iter()
            .enumerate()
            .map(
                |(index, part)| json!({"name": format!("PART_{index}"), "polygon": part.corners()}),
            )
            .collect();

        self.objects = Some(objects.into());
        self
    }

    pub fn outlines(&self) -> Option<Vec<Rect>> {
        let objects = self.objects.as_ref()?.as_array().unwrap();
        let outline_of = |object: &Value| {
            let polygon: Vec<[f64; 2]> = serde_json::from_value(object["polygon"].clone()).unwrap();

            Rect::around(polygon)
        };

        Some(objects.iter().map(outline_of).collect())
    }

    pub fn paused_in_every_way(&self) -> [Self; 2] {
        let mut by_macro = self.clone();
        let mut by_card = self.clone();

        by_macro
            .extras
            .insert("pause_resume".to_owned(), json!({"is_paused": true}));
        by_card.job = "paused";

        [by_macro, by_card]
    }

    pub fn tool(&self) -> &Tool {
        self.tools
            .iter()
            .find(|tool| tool.name == self.active_tool)
            .unwrap()
    }

    pub fn is_round(&self) -> bool {
        matches!(self.kinematics, "delta" | "rotary_delta" | "polar")
    }

    pub fn status(&self) -> Value {
        let mut toolhead = json!({
            "homed_axes": self.homed_axes,
            "axis_minimum": coordinate(self.axis_minimum),
            "axis_maximum": coordinate(self.axis_maximum),
            "extruder": self.active_tool,
        });
        let mut printer_settings = json!({"kinematics": self.kinematics});

        if let Some(height) = self.cone_start_z {
            toolhead["cone_start_z"] = height.into();
        }

        if self.kinematics == "delta" {
            printer_settings["print_radius"] = self.axis_maximum[0].into();
        }

        let mut settings = json!({"printer": printer_settings});
        let mut status = self.extras.clone();

        for tool in &self.tools {
            settings[tool.name] = json!({
                "nozzle_diameter": tool.nozzle,
                "filament_diameter": tool.filament,
                "max_extrude_cross_section": tool.max_cross_section,
                "max_extrude_only_distance": tool.longest_push,
            });
            status.insert(
                tool.name.to_owned(),
                json!({
                    "can_extrude": tool.can_extrude,
                    "temperature": tool.temperature,
                    "target": tool.target,
                }),
            );
        }

        if let Some(mesh) = &self.mesh {
            settings["bed_mesh"] = mesh.settings();
            status.insert("bed_mesh".to_owned(), json!({"profile_name": ""}));
        }

        for (section, value) in &self.extra_settings {
            settings[section] = value.clone();
        }

        status.insert("toolhead".to_owned(), toolhead);
        status.insert("configfile".to_owned(), json!({"settings": settings}));
        status.insert(
            "gcode_move".to_owned(),
            json!({
                "position": self.gcode.position,
                "gcode_position": self.gcode.gcode_position(),
            }),
        );

        if let Some(objects) = &self.objects {
            status.insert(
                "exclude_object".to_owned(),
                json!({"objects": objects, "excluded_objects": self.excluded, "current_object": null}),
            );
        }

        if let Some(filename) = &self.filename {
            status.insert(
                "print_stats".to_owned(),
                json!({"filename": filename, "state": self.job}),
            );
            status.insert(
                "virtual_sdcard".to_owned(),
                json!({"file_size": self.file_size, "file_position": self.file_position}),
            );
        }

        status.into()
    }
}

fn coordinate([x, y, z]: [f64; 3]) -> [f64; 4] {
    [x, y, z, 0.0]
}

#[derive(Clone, Debug, Default)]
pub struct Call {
    pub params: BTreeMap<String, String>,
    pub variables: BTreeMap<String, Value>,
}

impl Call {
    pub fn raw_params(&self) -> String {
        let words: Vec<String> = self
            .params
            .iter()
            .map(|(name, value)| format!("{name}={value}"))
            .collect();

        words.join(" ")
    }

    pub fn with(params: &[(&str, &str)]) -> Self {
        Self {
            params: params
                .iter()
                .map(|&(name, value)| (name.to_owned(), value.to_owned()))
                .collect(),
            variables: BTreeMap::new(),
        }
    }

    pub fn set(mut self, name: &str, value: impl Into<Value>) -> Self {
        self.variables.insert(name.to_owned(), value.into());
        self
    }

    pub fn measured(self, file: &str, part: Rect) -> Self {
        self.set("bounds_file", file)
            .set("bounds_file_size", FILE_SIZE)
            .set("bounds_minimum", json!(part.minimum))
            .set("bounds_maximum", json!(part.maximum))
    }

    pub fn without_tower(self, part: Rect) -> Self {
        self.set("bounds_minimum_without_tower", json!(part.minimum))
            .set("bounds_maximum_without_tower", json!(part.maximum))
    }
}
