use std::{collections::HashMap, time::Duration};

use serde_json::json;
use tiller_protocol::Request;

use super::Session;

const REACHES: f64 = 120.0;
const TOOLHEAD_CLAIMS: f64 = 235.0;
const AXES: [char; 4] = ['X', 'Y', 'Z', 'E'];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Modes {
    pub is_absolute: bool,
    pub extrudes_absolute: bool,
    pub speed: f64,
}

pub struct Klipper {
    pub modes: Modes,
    pub position: [f64; 4],
    pub is_cold: bool,
    saved: HashMap<String, Modes>,
}

impl Klipper {
    pub fn at(x: f64) -> Self {
        Self {
            modes: Modes {
                is_absolute: true,
                extrudes_absolute: true,
                speed: 1500.0,
            },
            position: [x, 100.0, 10.0, 0.0],
            is_cold: false,
            saved: HashMap::new(),
        }
    }

    pub fn report(&self, session: &mut Session, now: Duration) {
        let frame = json!({
            "jsonrpc": "2.0",
            "method": "notify_status_update",
            "params": [{
                "toolhead": {
                    "homed_axes": "xyz",
                    "extruder": "extruder",
                    "position": self.position,
                    "axis_minimum": [0.0, 0.0, 0.0, 0.0],
                    "axis_maximum": [TOOLHEAD_CLAIMS, TOOLHEAD_CLAIMS, TOOLHEAD_CLAIMS, 0.0]
                },
                "extruder": {"can_extrude": true},
                "gcode_move": {
                    "absolute_coordinates": self.modes.is_absolute,
                    "gcode_position": self.position
                }
            }, 1.0]
        });

        session.received(now, &frame.to_string()).unwrap();
    }

    pub fn answer_all(&mut self, session: &mut Session, now: Duration) {
        while let Some(frame) = session.next_frame() {
            self.answer(session, now, &frame);
        }
    }

    pub fn answer(&mut self, session: &mut Session, now: Duration, frame: &str) {
        let request: Request = serde_json::from_str(frame).unwrap();
        let sent: serde_json::Value = serde_json::from_str(frame).unwrap();

        assert_eq!(request.method, "printer.gcode.script");

        let mut answer = match self.run(sent["params"]["script"].as_str().unwrap()) {
            Ok(()) => json!({"result": "ok"}),
            Err(message) => json!({"error": {"code": 400, "message": message}}),
        };

        answer["jsonrpc"] = json!("2.0");
        answer["id"] = sent["id"].clone();

        self.report(session, now);
        session.received(now, &answer.to_string()).unwrap();
    }

    fn run(&mut self, script: &str) -> Result<(), String> {
        script.lines().try_for_each(|line| self.obey(line))
    }

    fn obey(&mut self, line: &str) -> Result<(), String> {
        let (command, arguments) = line.split_once(' ').unwrap_or((line, ""));

        match command {
            "G90" => self.modes.is_absolute = true,
            "G91" => self.modes.is_absolute = false,
            "M82" => self.modes.extrudes_absolute = true,
            "M83" => self.modes.extrudes_absolute = false,

            "SAVE_GCODE_STATE" => {
                self.saved.insert(arguments.to_owned(), self.modes);
            }

            "RESTORE_GCODE_STATE" => {
                self.modes = *self
                    .saved
                    .get(arguments)
                    .ok_or_else(|| format!("Unknown g-code state: {arguments}"))?;
            }

            "G1" => self.travel(arguments)?,
            _ => return Err(format!("Unknown command:\"{command}\"")),
        }

        Ok(())
    }

    fn travel(&mut self, words: &str) -> Result<(), String> {
        let mut destination = self.position;

        for word in words.split(' ') {
            let (letter, number) = word.split_at(1);
            let value: f64 = number.parse().unwrap();
            let axis = AXES.iter().position(|axis| letter.starts_with(*axis));

            let Some(axis) = axis else {
                self.modes.speed = value;
                continue;
            };

            let is_extruder = AXES[axis] == 'E';
            let is_absolute =
                self.modes.is_absolute && (!is_extruder || self.modes.extrudes_absolute);

            destination[axis] = if is_absolute {
                value
            } else {
                destination[axis] + value
            };

            if is_extruder && self.is_cold {
                return Err("Extrude below minimum temp".to_owned());
            }

            if !is_extruder && !(0.0..=REACHES).contains(&destination[axis]) {
                return Err("Move out of range".to_owned());
            }
        }

        self.position = destination;

        Ok(())
    }
}
