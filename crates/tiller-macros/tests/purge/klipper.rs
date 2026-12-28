use std::collections::HashMap;

use crate::printer::{GcodeState, Printer, Rect};

const CONE_NARROWS_BY: f64 = 20.0;

#[derive(Clone, Debug, PartialEq)]
pub enum Refusal {
    OutOfRange { x: f64, y: f64, z: f64 },
    MoveExceedsMaximumExtrusion { area: f64 },
    ExtrudeOnlyMoveTooLong { distance: f64 },
    InvalidSpeed(f64),
    TooCold,
    NotHomed,
}

#[derive(Clone, Copy, Debug)]
pub struct Stroke {
    pub from: [f64; 4],
    pub to: [f64; 4],
    pub speed: f64,
}

impl Stroke {
    pub fn filament(&self) -> f64 {
        self.to[3] - self.from[3]
    }

    pub fn travel(&self) -> f64 {
        length(&self.delta()[..3])
    }

    pub fn moves_sideways(&self) -> bool {
        length(&self.delta()[..2]) > 0.0
    }

    pub fn seconds(&self) -> f64 {
        let distance = if self.travel() > 0.0 {
            self.travel()
        } else {
            self.filament().abs()
        };

        distance / self.speed
    }

    pub fn footprint(&self) -> Rect {
        Rect::around([[self.from[0], self.from[1]], [self.to[0], self.to[1]]])
    }

    pub fn lowest(&self) -> f64 {
        self.from[2].min(self.to[2])
    }

    fn delta(&self) -> [f64; 4] {
        std::array::from_fn(|axis| self.to[axis] - self.from[axis])
    }
}

fn length(parts: &[f64]) -> f64 {
    parts.iter().map(|part| part * part).sum::<f64>().sqrt()
}

#[derive(Debug)]
pub struct Motion {
    pub strokes: Vec<Stroke>,
    pub state: GcodeState,
    pub frames_at: Vec<[f64; 4]>,
    pub held_for: f64,
    pub saved: HashMap<String, GcodeState>,
}

impl Motion {
    pub fn run(printer: &Printer, script: &[String]) -> Result<Self, Refusal> {
        Self::run_after(printer, script, HashMap::new())
    }

    pub fn run_after(
        printer: &Printer,
        script: &[String],
        saved: HashMap<String, GcodeState>,
    ) -> Result<Self, Refusal> {
        let mut machine = Machine {
            printer,
            state: printer.gcode.clone(),
            saved,
            strokes: Vec::new(),
            frames_at: Vec::new(),
            held_for: 0.0,
        };

        for line in script {
            machine.command(line)?;
        }

        Ok(Self {
            strokes: machine.strokes,
            state: machine.state,
            frames_at: machine.frames_at,
            held_for: machine.held_for,
            saved: machine.saved,
        })
    }

    pub fn pushed(&self) -> f64 {
        self.strokes
            .iter()
            .map(|stroke| stroke.filament().max(0.0))
            .sum()
    }

    pub fn pulled(&self) -> f64 {
        self.strokes
            .iter()
            .map(|stroke| (-stroke.filament()).max(0.0))
            .sum()
    }

    pub fn deposits(&self) -> impl Iterator<Item = &Stroke> {
        self.strokes.iter().filter(|stroke| stroke.filament() > 0.0)
    }

    pub fn deposit_area(&self) -> Rect {
        Rect::around(self.deposits().flat_map(|stroke| {
            let footprint = stroke.footprint();
            [footprint.minimum, footprint.maximum]
        }))
    }
}

struct Machine<'a> {
    printer: &'a Printer,
    state: GcodeState,
    saved: HashMap<String, GcodeState>,
    strokes: Vec<Stroke>,
    frames_at: Vec<[f64; 4]>,
    held_for: f64,
}

impl Machine<'_> {
    fn command(&mut self, line: &str) -> Result<(), Refusal> {
        let mut words = line.split(' ');

        let command = words.next().unwrap();
        let words: Vec<&str> = words.collect();

        match command {
            "G1" => return self.go(&words),
            "G90" => self.state.absolute_coordinates = true,
            "G91" => self.state.absolute_coordinates = false,
            "M82" => self.state.absolute_extrude = true,
            "M83" => self.state.absolute_extrude = false,

            "M220" => {
                let factor = percentage(&words) / 60.0;

                self.state.speed *= factor / self.state.speed_factor;
                self.state.speed_factor = factor;
            }

            "M221" => {
                let factor = percentage(&words);
                let extruded = self.state.gcode_position()[3];

                self.state.base[3] = self.state.position[3] - extruded * factor;
                self.state.extrude_factor = factor;
            }

            "SAVE_GCODE_STATE" => {
                self.saved.insert(name(&words), self.state.clone());
            }

            "M400" => {}
            "G4" => self.held_for += milliseconds(&words) / 1000.0,
            "_TIMELAPSE_NEW_FRAME" => self.frames_at.push(self.state.position),
            "RESTORE_GCODE_STATE" => return self.restore(&words),
            _ => panic!("an unknown command: {line}"),
        }

        Ok(())
    }

    fn restore(&mut self, words: &[&str]) -> Result<(), Refusal> {
        let saved = self.saved[&name(words)].clone();
        let from = self.state.position;

        self.state = GcodeState {
            position: from,
            ..saved
        };
        self.state.base[3] += from[3] - saved.position[3];

        match words[1..] {
            [] => Ok(()),

            ["MOVE=1", speed] => {
                self.state.position[..3].copy_from_slice(&saved.position[..3]);
                self.travel(Stroke {
                    from,
                    to: self.state.position,
                    speed: speed.strip_prefix("MOVE_SPEED=").unwrap().parse().unwrap(),
                })
            }

            _ => panic!("an unknown way to restore: {words:?}"),
        }
    }

    fn go(&mut self, words: &[&str]) -> Result<(), Refusal> {
        let from = self.state.position;

        for word in words {
            let (letter, value) = word.split_at(1);
            let value: f64 = value.parse().unwrap();

            match letter {
                "X" => self.set_axis(0, value),
                "Y" => self.set_axis(1, value),
                "Z" => self.set_axis(2, value),
                "E" => self.set_extruder(value),
                "F" if value > 0.0 => self.state.speed = value * self.state.speed_factor,
                "F" => return Err(Refusal::InvalidSpeed(value)),
                _ => panic!("an unknown word: {word}"),
            }
        }

        self.travel(Stroke {
            from,
            to: self.state.position,
            speed: self.state.speed,
        })
    }

    fn travel(&mut self, stroke: Stroke) -> Result<(), Refusal> {
        if stroke.travel() == 0.0 && stroke.filament() == 0.0 {
            return Ok(());
        }

        if stroke.travel() > 0.0 && self.printer.homed_axes != "xyz" {
            return Err(Refusal::NotHomed);
        }

        self.check_range(&stroke)?;
        self.check_extrusion(&stroke)?;
        self.strokes.push(stroke);

        Ok(())
    }

    fn set_axis(&mut self, axis: usize, value: f64) {
        if self.state.absolute_coordinates {
            self.state.position[axis] = value + self.state.base[axis];
        } else {
            self.state.position[axis] += value;
        }
    }

    fn set_extruder(&mut self, value: f64) {
        let value = value * self.state.extrude_factor;

        if self.state.absolute_coordinates && self.state.absolute_extrude {
            self.state.position[3] = value + self.state.base[3];
        } else {
            self.state.position[3] += value;
        }
    }

    fn check_range(&self, stroke: &Stroke) -> Result<(), Refusal> {
        let [x, y, z, _] = stroke.to;
        let Printer {
            axis_minimum,
            axis_maximum,
            cone_start_z,
            ..
        } = self.printer;

        let sideways_allowed = if self.printer.is_round() {
            let reach = match cone_start_z {
                Some(start) => axis_maximum[0] - (z - start).max(0.0) * CONE_NARROWS_BY,
                None if self.printer.kinematics == "rotary_delta" => axis_maximum[2] - z,
                None => axis_maximum[0],
            };

            x.hypot(y) <= reach.clamp(0.0, axis_maximum[0])
        } else {
            (0..2).all(|axis| (axis_minimum[axis]..=axis_maximum[axis]).contains(&stroke.to[axis]))
        };

        if sideways_allowed && (axis_minimum[2]..=axis_maximum[2]).contains(&z) {
            Ok(())
        } else {
            Err(Refusal::OutOfRange { x, y, z })
        }
    }

    fn check_extrusion(&self, stroke: &Stroke) -> Result<(), Refusal> {
        let tool = self.printer.tool();
        let filament = stroke.filament();

        let area = filament / stroke.travel() * tool.filament_area();

        if filament == 0.0 {
            Ok(())
        } else if !tool.can_extrude {
            Err(Refusal::TooCold)
        } else if !stroke.moves_sideways() || filament < 0.0 {
            if filament.abs() > tool.longest_push {
                Err(Refusal::ExtrudeOnlyMoveTooLong { distance: filament })
            } else {
                Ok(())
            }
        } else if area > tool.max_cross_section {
            Err(Refusal::MoveExceedsMaximumExtrusion { area })
        } else {
            Ok(())
        }
    }
}

fn percentage(words: &[&str]) -> f64 {
    words[0].strip_prefix('S').unwrap().parse::<f64>().unwrap() / 100.0
}

fn milliseconds(words: &[&str]) -> f64 {
    words[0].strip_prefix('P').unwrap().parse().unwrap()
}

fn name(words: &[&str]) -> String {
    words[0].strip_prefix("NAME=").unwrap().to_owned()
}
