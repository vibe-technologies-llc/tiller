use serde_json::json;

use super::{
    Departure, Event, Klippy,
    jobs::{DONE, Job, Outcome, Step, Wait},
};
use crate::{
    cartographer::{
        DEFAULT_MODEL, DEFAULT_TOUCH_MAX, DEFAULT_TOUCH_MAX_SAMPLES,
        DEFAULT_TOUCH_RETRACT_DISTANCE, DEFAULT_TOUCH_SAMPLE_RANGE, DEFAULT_TOUCH_SAMPLES,
        DEFAULT_TOUCH_SPEED, DEFAULT_TOUCH_START, DEFAULT_TOUCH_VERIFICATION_SAMPLES,
        FORCE_HOME_Z_OFFSET, LIFT_SPEED, MAX_TOUCH_TEMPERATURE, MAX_TOUCH_TEMPERATURE_EPSILON,
        SCAN_SWEEP_LOW_Z, TOUCH_HOME_Z_HOP, TRAVEL_SPEED, TouchCalibration, X_OFFSET, Y_OFFSET,
        ZERO_REFERENCE_POSITION, format_distance, format_speed, scan_model_section,
        touch_model_section,
    },
    command::Command,
    config_file::{POSITION_OF_THE_ENDSTOP, Z_STEPPER, mesh_section},
    heater::HeaterName,
    led::{CHAIN_COUNT, Color, LED},
    literal::parse_literal,
    manual_probe::{ActiveManualProbe, DEFAULT_SPEED, Finalizer, ManualMesh, TestZ, Z_BOB_MINIMUM},
    mesh::{
        ADAPTIVE_MARGIN, Adaptation, Area, DEFAULT_PROFILE, FEWEST_PROBES, Grid, MESH_MAXIMUM,
        MESH_MINIMUM, Surface,
    },
    plant::{Saved, SimProbe},
    position::Axis,
    refusal::Refusal,
    toolhead::{AXIS_MAXIMUM, LONGEST_SMOOTH_TIME},
};

const FAN_FULL: f64 = 255.0;
const Z: usize = 2;
const MANUAL_MESH_TRAVEL_SPEED: f64 = 50.0;
const MANUAL_MESH_HORIZONTAL_Z: f64 = 5.0;

impl Klippy {
    pub(super) fn heat(
        &mut self,
        name: HeaterName,
        degrees: Option<f64>,
        must_wait: bool,
    ) -> Outcome {
        let degrees = degrees.unwrap_or_default();

        self.heater(name).aim(degrees)?;
        self.idle.note_motion(self.now);

        Ok((must_wait && degrees != 0.0).then(|| self.wait_for_heater(name)))
    }

    pub(super) fn heat_extruder(&mut self, command: &Command, must_wait: bool) -> Outcome {
        let degrees = command.number("S")?;

        if command.count("T")?.is_some_and(|extruder| extruder != 0) {
            return if degrees.unwrap_or_default() <= 0.0 {
                DONE
            } else {
                Err(Refusal::ExtruderNotConfigured)
            };
        }

        self.heat(HeaterName::Extruder, degrees, must_wait)
    }

    pub(super) fn set_heater(&mut self, command: &Command) -> Outcome {
        let name = match command.choice("HEATER", &["heater_bed", "extruder"])? {
            "extruder" => HeaterName::Extruder,
            _ => HeaterName::Bed,
        };

        self.heat(name, command.number("TARGET")?, false)
    }

    pub(super) fn set_part_fan(&mut self, command: &Command) -> Outcome {
        let speed = command.number_from("S", 0.0)?.unwrap_or(FAN_FULL) / FAN_FULL;

        self.outputs.fan = speed.min(1.0);

        DONE
    }

    pub(super) fn set_exhaust_fan(&mut self, command: &Command) -> Outcome {
        command.choice("FAN", &["exhaust"])?;

        let speed = command
            .number_from("SPEED", 0.0)?
            .ok_or(Refusal::FanWithoutSpeed)?;

        self.outputs.exhaust = speed.min(1.0);

        DONE
    }

    pub(super) fn set_pin(&mut self, command: &Command) -> Outcome {
        let pin = command.choice("PIN", &["caselight", "supply"])?;
        let value = command
            .number_within("VALUE", 0.0, 1.0)?
            .ok_or(Refusal::PinWithoutValue)?;

        match pin {
            "supply" if ![0.0, 1.0].contains(&value) => return Err(Refusal::PinNeitherOnNorOff),
            "supply" => self.outputs.supply = value,
            _ => self.outputs.caselight = value,
        }

        DONE
    }

    pub(super) fn set_filament_sensor(&mut self, command: &Command) -> Outcome {
        command.choice("SENSOR", &["runout"])?;

        self.runout.is_enabled = command.whole("ENABLE")?.unwrap_or(1) != 0;

        DONE
    }

    pub(super) fn set_velocity_limit(&mut self, command: &Command) -> Outcome {
        let velocity = command.number_above("VELOCITY", 0.0)?;
        let accel = command.number_above("ACCEL", 0.0)?;
        let corner = command.number_from("SQUARE_CORNER_VELOCITY", 0.0)?;
        let cruise = command.number_below("MINIMUM_CRUISE_RATIO", 0.0, 1.0)?;

        let limits = &mut self.toolhead.limits;

        limits.max_velocity = velocity.unwrap_or(limits.max_velocity);
        limits.max_accel = accel.unwrap_or(limits.max_accel);
        limits.square_corner_velocity = corner.unwrap_or(limits.square_corner_velocity);
        limits.minimum_cruise_ratio = cruise.unwrap_or(limits.minimum_cruise_ratio);

        if [velocity, accel, corner, cruise] == [None; 4] {
            let limits = self.toolhead.limits;

            self.respond_info(&format!(
                "max_velocity: {:.6}\nmax_accel: {:.6}\nminimum_cruise_ratio: {:.6}\n\
                 square_corner_velocity: {:.6}",
                limits.max_velocity,
                limits.max_accel,
                limits.minimum_cruise_ratio,
                limits.square_corner_velocity
            ));
        }

        DONE
    }

    pub(super) fn set_acceleration(&mut self, command: &Command) -> Outcome {
        let accel = if let Some(accel) = command.number_above("S", 0.0)? {
            Some(accel)
        } else {
            let printing = command.number_above("P", 0.0)?;
            let travelling = command.number_above("T", 0.0)?;

            printing.zip(travelling).map(|(p, t)| p.min(t))
        };

        match accel {
            Some(accel) => self.toolhead.limits.max_accel = accel,
            None => self.respond_info(&format!("Invalid M204 command \"{}\"", command.line())),
        }

        DONE
    }

    pub(super) fn set_pressure_advance(&mut self, command: &Command) -> Outcome {
        if command.text("EXTRUDER").is_some() {
            command.choice("EXTRUDER", &["extruder"])?;
        }

        let advance = command.number_from("ADVANCE", 0.0)?;
        let smooth_time = command.number_within("SMOOTH_TIME", 0.0, LONGEST_SMOOTH_TIME)?;

        let current = &mut self.toolhead.pressure_advance;

        current.advance = advance.unwrap_or(current.advance);
        current.smooth_time = smooth_time.unwrap_or(current.smooth_time);

        let message = format!(
            "pressure_advance: {:.6}\npressure_advance_smooth_time: {:.6}",
            current.advance, current.smooth_time
        );

        self.respond_info(&message);

        DONE
    }

    pub(super) fn set_led(&mut self, command: &Command) -> Outcome {
        command.choice("LED", &[LED])?;

        let mut color = Color::default();

        for (channel, name) in color.iter_mut().zip(["RED", "GREEN", "BLUE", "WHITE"]) {
            *channel = command.number_within(name, 0.0, 1.0)?.unwrap_or_default();
        }

        let chips = i64::try_from(CHAIN_COUNT).unwrap_or(i64::MAX);
        let position = command.whole_within("INDEX", 1, chips)?;

        command.whole("TRANSMIT")?;

        let is_synced = command.whole("SYNC")?.unwrap_or(1) != 0;

        match position.and_then(|position| usize::try_from(position).ok()) {
            Some(position) => self.led.set(position, color),
            None => self.led.set_all(color),
        }

        if is_synced {
            self.idle.note_motion(self.now);
        }

        DONE
    }

    pub(super) fn set_variable(&mut self, command: &Command) -> Outcome {
        let names: Vec<&str> = self.macros.names().collect();
        let name = command.choice("MACRO", &names)?.to_owned();
        let variable = command.required("VARIABLE")?;
        let text = command.required("VALUE")?;

        if !self.macros.has_variable(&name, variable) {
            return Err(Refusal::UnknownVariable {
                name: variable.to_owned(),
            });
        }

        let value = parse_literal(text).ok_or_else(|| Refusal::NotALiteral {
            value: text.to_owned(),
            line: command.line().to_owned(),
        })?;

        self.macros.change().set(&name, variable, value);

        DONE
    }

    pub(super) fn calibrate_mesh(&mut self, command: &Command, job: &mut Job) -> Outcome {
        let profile = command.text("PROFILE").unwrap_or(DEFAULT_PROFILE);

        if profile.trim().is_empty() {
            return Err(Refusal::EmptyMeshParameter { name: "PROFILE" });
        }

        self.mesh.change().begin_calibration();

        let asked = asked_area(command)?;
        let (grid, profile) = match self.adapted_area(command, asked.count)? {
            Some(area) => (Grid::over(area)?, None),
            None => (Grid::over(asked)?, Some(profile.to_owned())),
        };
        let method = command
            .text("METHOD")
            .unwrap_or("automatic")
            .to_ascii_lowercase();

        if self.manual_probe.is_some() {
            return Err(Refusal::AlreadyInManualProbe);
        }

        if self.probe == SimProbe::None || method == "manual" {
            let horizontal_move_z = command
                .number("HORIZONTAL_MOVE_Z")?
                .unwrap_or(MANUAL_MESH_HORIZONTAL_Z);
            let points: Vec<[f64; 2]> = grid.path().collect();
            let [first_x, first_y] = points[0];

            self.probe_move(
                [None, None, Some(horizontal_move_z)],
                MANUAL_MESH_TRAVEL_SPEED,
            )?;
            self.probe_move(
                [Some(first_x), Some(first_y), None],
                MANUAL_MESH_TRAVEL_SPEED,
            )?;
            self.begin_manual_probe(
                DEFAULT_SPEED,
                Finalizer::BedMesh(ManualMesh {
                    grid,
                    points,
                    results: Vec::new(),
                    profile,
                    horizontal_move_z,
                }),
            );

            return DONE;
        }

        job.run_next(Self::probing_steps(grid, profile));

        DONE
    }

    pub(super) fn start_manual_probe(&mut self, command: &Command) -> Outcome {
        if self.manual_probe.is_some() {
            return Err(Refusal::AlreadyInManualProbe);
        }

        let speed = command.number("SPEED")?.unwrap_or(DEFAULT_SPEED);

        self.begin_manual_probe(speed, Finalizer::ManualProbe);

        DONE
    }

    pub(super) fn testz(&mut self, command: &Command) -> Outcome {
        let raw = command.required("Z")?;
        let request = match raw {
            "+" => TestZ::UpHalf,
            "++" => TestZ::UpFull,
            "-" => TestZ::DownHalf,
            "--" => TestZ::DownFull,
            _ => TestZ::Delta(command.number("Z")?.unwrap_or_default()),
        };

        let current_z = self.toolhead.commanded()[Z];
        let (speed, next_z) = {
            let Some(active) = self.manual_probe.as_mut() else {
                return DONE;
            };

            (active.speed(), active.next_z(current_z, request))
        };

        if let Err(refusal) = self.move_manual_probe_z(next_z, speed) {
            let _ = self.finalize_manual_probe(false, None);

            return Err(refusal);
        }

        let new_z = self.toolhead.commanded()[Z];

        if next_z.to_bits() != current_z.to_bits() && new_z.to_bits() == current_z.to_bits() {
            self.respond_info("WARNING: No change in position (reached stepper resolution)");
        }

        if let Some(active) = self.manual_probe.as_mut() {
            let line = active.update_bounds(new_z);

            self.respond_info(&line);
        }

        DONE
    }

    pub(super) fn accept_manual_probe(&mut self, job: &mut Job) -> Outcome {
        let position = self.toolhead.commanded();
        let can_accept = self
            .manual_probe
            .as_ref()
            .is_some_and(|active| active.can_accept(position));

        if !can_accept {
            self.respond_info(
                "Manual probe failed! Use TESTZ commands to position the\n\
                 nozzle prior to running ACCEPT.",
            );

            let _ = self.finalize_manual_probe(false, None);

            return DONE;
        }

        self.finalize_manual_probe(true, Some(job))?;

        DONE
    }

    pub(super) fn abort_manual_probe(&mut self, _job: &mut Job) -> Outcome {
        let _ = self.finalize_manual_probe(false, None);

        DONE
    }

    fn begin_manual_probe(&mut self, speed: f64, finalizer: Finalizer) {
        let position = self.toolhead.commanded();
        let mut active = ActiveManualProbe::start(position, speed, finalizer);

        self.respond_info(
            "Starting manual Z probe. Use TESTZ to adjust position.\n\
             Finish with ACCEPT or ABORT command.",
        );

        let line = active.update_bounds(position[Z]);

        self.manual_probe = Some(active);
        self.respond_info(&line);
    }

    fn move_manual_probe_z(&mut self, target_z: f64, speed: f64) -> Result<(), Refusal> {
        let current_z = self.toolhead.commanded()[Z];
        let bob_z = target_z + Z_BOB_MINIMUM;

        if current_z < bob_z {
            self.probe_move([None, None, Some(bob_z)], speed)?;
        }

        self.probe_move([None, None, Some(target_z)], speed)
    }

    fn finalize_manual_probe(
        &mut self,
        success: bool,
        job: Option<&mut Job>,
    ) -> Result<(), Refusal> {
        let Some(active) = self.manual_probe.take() else {
            return Ok(());
        };
        let accepted_z = success.then(|| self.toolhead.commanded()[Z]);

        match active.into_finalizer() {
            Finalizer::ManualProbe => {
                if let Some(z) = accepted_z {
                    self.respond_info(&format!("Z position is {z:.3}"));
                }
            }

            Finalizer::CartographerScan { model } => {
                if accepted_z.is_none() {
                    self.toolhead.clear_z_homing_state();
                    return Ok(());
                }

                self.set_forced_z_position(SCAN_SWEEP_LOW_Z);

                if let Some(job) = job {
                    job.run_next([
                        Step::CartographerScanSweepUp {
                            model: model.clone(),
                        },
                        Step::CartographerScanSweepDown,
                        Step::CartographerScanSweepFinish { model },
                    ]);
                }
            }

            Finalizer::BedMesh(mut mesh) => {
                let Some(z) = accepted_z else {
                    return Ok(());
                };

                mesh.results.push(z);
                self.probe_move(
                    [None, None, Some(mesh.horizontal_move_z)],
                    MANUAL_MESH_TRAVEL_SPEED,
                )?;

                if mesh.results.len() >= mesh.points.len() {
                    self.mesh.change().finish_manual_calibration(
                        mesh.grid,
                        &mesh.results,
                        mesh.profile.as_deref(),
                    );
                    self.respond_info("Mesh Bed Leveling Complete");

                    if let Some(profile) = mesh.profile {
                        self.save_mesh(&profile);
                    }
                } else {
                    let [x, y] = mesh.points[mesh.results.len()];

                    self.probe_move([Some(x), Some(y), None], MANUAL_MESH_TRAVEL_SPEED)?;
                    self.begin_manual_probe(DEFAULT_SPEED, Finalizer::BedMesh(mesh));
                }
            }
        }

        Ok(())
    }

    fn adapted_area(
        &mut self,
        command: &Command,
        usual_count: [u32; 2],
    ) -> Result<Option<Area>, Refusal> {
        let count = self.exclusion.object_count();

        if command.whole("ADAPTIVE")?.unwrap_or_default() == 0 || count == 0 {
            return Ok(None);
        }

        let margin = command
            .number("ADAPTIVE_MARGIN")?
            .unwrap_or(ADAPTIVE_MARGIN);

        self.respond_info(&format!("Found {count} objects"));

        let adaptation = self
            .exclusion
            .outline()
            .and_then(|outline| Adaptation::around(&outline, margin, usual_count))
            .ok_or_else(|| Refusal::Internal {
                command: command.name().to_owned(),
            })?;

        self.report_adaptation(adaptation, usual_count);

        Ok(Some(adaptation.area))
    }

    fn report_adaptation(&mut self, adaptation: Adaptation, usual_count: [u32; 2]) {
        let [lowest_x, lowest_y] = MESH_MINIMUM;
        let [highest_x, highest_y] = MESH_MAXIMUM;
        let [ratio_x, ratio_y] = adaptation.ratio;
        let [usually_across, usually_along] = usual_count;
        let [across, along] = adaptation.area.count;

        self.respond_info(&format!(
            "Original mesh bounds: (({lowest_x:?}, {lowest_y:?}),({highest_x:?}, {highest_y:?}))"
        ));
        self.respond_info(&format!(
            "Original probe count: ({usually_across},{usually_along})"
        ));
        self.respond_info(&format!(
            "Adapted mesh bounds: ({:?},{:?})",
            adaptation.area.minimum, adaptation.area.maximum
        ));
        self.respond_info(&format!("Ratio: ({ratio_x:?}, {ratio_y:?})"));
        self.respond_info(&format!("Adapted probe count: ({across},{along})"));
    }

    pub(super) fn save_config(&mut self, job: &mut Job) -> Outcome {
        let way = self.endstops_to_save[Z] - self.toolhead.endstop(Axis::Z);
        let has_moved_the_endstop = way.abs() > f64::EPSILON;

        if self.mesh.profiles().is_empty()
            && !has_moved_the_endstop
            && self.cartographer.scan_models().is_empty()
            && self.cartographer.touch_models().is_empty()
        {
            return DONE;
        }

        if self.is_config_protected {
            return Err(Refusal::ConfigNotWritten);
        }

        self.events.push(Event::Saved(Saved {
            meshes: self.mesh.profiles().clone(),
            endstops: self.endstops_to_save,
            scan_models: self.cartographer.scan_models().clone(),
            touch_models: self.cartographer.touch_models().clone(),
        }));
        self.leave(Departure::Restart, job)
    }

    pub(super) fn set_forced_z_position(&mut self, z: f64) {
        self.toolhead.set_z_position(z);
        self.forget_last_move();
        self.moves.note_homed(Axis::Z.index());
    }

    pub(super) fn check_cartographer_touch_temperature(&self) -> Result<(), Refusal> {
        let actual = self.extruder.reading().max(self.extruder.target());
        let limit = f64::from(i32::try_from(MAX_TOUCH_TEMPERATURE).unwrap_or(150));

        if actual > limit + MAX_TOUCH_TEMPERATURE_EPSILON {
            return Err(Refusal::CartographerTooHot {
                max_temp: MAX_TOUCH_TEMPERATURE,
                actual,
            });
        }

        Ok(())
    }

    pub(super) fn cartographer_scan_calibrate(
        &mut self,
        command: &Command,
        job: &mut Job,
    ) -> Outcome {
        let model = command
            .text("MODEL")
            .unwrap_or(DEFAULT_MODEL)
            .to_ascii_lowercase();
        let raw_method = command.text("METHOD").unwrap_or("manual");
        let method = match raw_method.to_ascii_lowercase().as_str() {
            "manual" => "manual",
            "touch" => "touch",

            _ => {
                return Err(Refusal::CartographerInvalidChoice {
                    value: raw_method.to_owned(),
                    parameter: "METHOD",
                    valid: "'touch', 'manual'",
                });
            }
        };

        if !self.toolhead.is_homed(Axis::X) || !self.toolhead.is_homed(Axis::Y) {
            return Err(Refusal::CartographerNotHomedXY);
        }

        let [ref_x, ref_y] = ZERO_REFERENCE_POSITION;

        self.probe_move([Some(ref_x), Some(ref_y), None], TRAVEL_SPEED)?;

        if method == "touch" {
            if !self.toolhead.is_homed(Axis::Z) {
                return Err(Refusal::CartographerZNotHomed);
            }

            if !self.cartographer.has_touch_model() {
                return Err(Refusal::CartographerModelNotLoaded { kind: "Touch" });
            }

            self.check_cartographer_touch_temperature()?;

            let current = self.toolhead.commanded();

            if current[Z] < DEFAULT_TOUCH_RETRACT_DISTANCE {
                self.probe_move(
                    [None, None, Some(DEFAULT_TOUCH_RETRACT_DISTANCE)],
                    LIFT_SPEED,
                )?;
            }

            self.probe_move([None, None, Some(0.0)], DEFAULT_TOUCH_SPEED)?;
            self.probe_move(
                [None, None, Some(DEFAULT_TOUCH_RETRACT_DISTANCE)],
                LIFT_SPEED,
            )?;
            self.set_forced_z_position(DEFAULT_TOUCH_RETRACT_DISTANCE);
            self.probe_move(
                [Some(ref_x - X_OFFSET), Some(ref_y - Y_OFFSET), None],
                TRAVEL_SPEED,
            )?;
            job.run_next([
                Step::CartographerScanSweepUp {
                    model: model.clone(),
                },
                Step::CartographerScanSweepDown,
                Step::CartographerScanSweepFinish { model },
            ]);
            return Ok(Some(Wait::Motion));
        }

        if self.manual_probe.is_some() {
            return Err(Refusal::AlreadyInManualProbe);
        }

        self.set_forced_z_position(AXIS_MAXIMUM[Z] - FORCE_HOME_Z_OFFSET);
        self.respond("Triggering manual probe, please bring nozzle to 0.1mm above the bed");
        self.begin_manual_probe(DEFAULT_SPEED, Finalizer::CartographerScan { model });
        DONE
    }

    pub(super) fn cartographer_touch_calibrate(
        &mut self,
        command: &Command,
        job: &mut Job,
    ) -> Outcome {
        let model = command
            .text("MODEL")
            .unwrap_or(DEFAULT_MODEL)
            .to_ascii_lowercase();
        let speed = command
            .number_within("SPEED", 1.0, 5.0)?
            .unwrap_or(DEFAULT_TOUCH_SPEED);
        let start = u32::try_from(
            command
                .whole_from("START", 100)?
                .unwrap_or(i64::from(DEFAULT_TOUCH_START)),
        )
        .unwrap_or(u32::MAX);
        let max = u32::try_from(
            command
                .whole_from("MAX", 100)?
                .unwrap_or(i64::from(DEFAULT_TOUCH_MAX)),
        )
        .unwrap_or(u32::MAX);
        let samples = u32::try_from(
            command
                .whole_from("SAMPLES", 3)?
                .unwrap_or(i64::from(DEFAULT_TOUCH_SAMPLES)),
        )
        .unwrap_or(u32::MAX);
        let sample_range = command
            .number_within("SAMPLE_RANGE", 0.001, 0.015)?
            .unwrap_or(DEFAULT_TOUCH_SAMPLE_RANGE);
        let max_verify_range = command
            .number("MAX_VERIFY_RANGE")?
            .unwrap_or(sample_range * 2.0);
        let verification_samples = u32::try_from(
            command
                .whole_within("VERIFICATION_SAMPLES", 3, 20)?
                .unwrap_or(i64::from(DEFAULT_TOUCH_VERIFICATION_SAMPLES)),
        )
        .unwrap_or(DEFAULT_TOUCH_VERIFICATION_SAMPLES);

        if max < start {
            return Err(Refusal::CartographerMaxBelowStart { max, start });
        }

        if samples > DEFAULT_TOUCH_MAX_SAMPLES {
            return Err(Refusal::CartographerTooManySamples {
                samples,
                max_samples: DEFAULT_TOUCH_MAX_SAMPLES,
            });
        }

        if max_verify_range < sample_range {
            return Err(Refusal::CartographerVerifyRangeTooSmall {
                max_verify_range,
                sample_range,
            });
        }

        if max_verify_range > sample_range * 4.0 {
            return Err(Refusal::CartographerVerifyRangeTooLarge {
                max_verify_range,
                limit: sample_range * 4.0,
            });
        }

        if !self.toolhead.is_homed(Axis::X) || !self.toolhead.is_homed(Axis::Y) {
            return Err(Refusal::CartographerNotHomedXY);
        }

        let [ref_x, ref_y] = ZERO_REFERENCE_POSITION;

        self.probe_move([Some(ref_x), Some(ref_y), None], TRAVEL_SPEED)?;
        self.respond(format!(
            "Starting touch calibration (speed={}, range={start}-{max})",
            format_speed(speed)
        ));
        self.respond(format!(
            "Screening: {samples} samples within {}mm range. Verification: {verification_samples} samples within {}mm range",
            format_distance(sample_range),
            format_distance(max_verify_range)
        ));

        let z_was_homed = self.toolhead.is_homed(Axis::Z);

        if !z_was_homed {
            self.set_forced_z_position(AXIS_MAXIMUM[Z] - FORCE_HOME_Z_OFFSET);
        }

        let calibration = TouchCalibration {
            model,
            speed,
            start,
            max,
            samples,
            sample_range,
            max_verify_range,
            verification_samples,
            z_was_homed,
        };

        job.run_next([
            Step::CartographerTouchScreen(calibration.clone()),
            Step::CartographerTouchFinish(calibration),
        ]);
        Ok(Some(Wait::Motion))
    }

    pub(super) fn cartographer_scan_model(&mut self, command: &Command) -> Outcome {
        if let Some(load) = command.text("LOAD") {
            let name = load.to_ascii_lowercase();

            self.respond(format!("Loading scan model: {name}"));
            self.cartographer.change().load_scan_model(&name)?;
            return DONE;
        }

        if let Some(remove) = command.text("REMOVE") {
            let name = remove.to_ascii_lowercase();

            self.respond(format!("Removing scan model: {name}"));
            self.config.change().change(scan_model_section(&name), None);
            self.cartographer.change().remove_scan_model(&name);
            return DONE;
        }

        let available = self.cartographer.scan_names();

        self.respond(format!("Available scan models: {available}"));
        DONE
    }

    pub(super) fn cartographer_touch_model(&mut self, command: &Command) -> Outcome {
        if let Some(load) = command.text("LOAD") {
            let name = load.to_ascii_lowercase();

            self.respond(format!("Loading touch model: {name}"));
            self.cartographer.change().load_touch_model(&name)?;
            return DONE;
        }

        if let Some(remove) = command.text("REMOVE") {
            let name = remove.to_ascii_lowercase();

            self.respond(format!("Removing touch model: {name}"));
            self.config
                .change()
                .change(touch_model_section(&name), None);
            self.cartographer.change().remove_touch_model(&name);
            return DONE;
        }

        let available = self.cartographer.touch_names();

        self.respond(format!("Available touch models: {available}"));
        DONE
    }

    pub(super) fn cartographer_touch_home(&mut self, job: &mut Job) -> Outcome {
        if !self.toolhead.is_homed(Axis::X) || !self.toolhead.is_homed(Axis::Y) {
            return Err(Refusal::CartographerTouchHomeNotHomedXY);
        }

        if !self.cartographer.has_touch_model() {
            return Err(Refusal::CartographerModelNotLoaded { kind: "Touch" });
        }

        self.check_cartographer_touch_temperature()?;

        let z_was_homed = self.toolhead.is_homed(Axis::Z);

        if !z_was_homed {
            self.set_forced_z_position(AXIS_MAXIMUM[Z] - FORCE_HOME_Z_OFFSET);
        }

        let z_hop = (self.toolhead.commanded()[Z] + TOUCH_HOME_Z_HOP).min(AXIS_MAXIMUM[Z]);
        let contact_z = (z_hop - DEFAULT_TOUCH_RETRACT_DISTANCE).max(0.0);
        let [ref_x, ref_y] = ZERO_REFERENCE_POSITION;

        self.probe_move([None, None, Some(z_hop)], LIFT_SPEED)?;
        self.probe_move([Some(ref_x), Some(ref_y), None], TRAVEL_SPEED)?;
        self.probe_move([None, None, Some(contact_z)], DEFAULT_TOUCH_SPEED)?;
        self.probe_move([None, None, Some(z_hop)], LIFT_SPEED)?;
        job.run_next([Step::CartographerTouchHomeFinish { z_was_homed }]);
        Ok(Some(Wait::Motion))
    }

    pub(super) fn apply_offset_to_the_endstop(&mut self) {
        let offset = self.moves.now.origin[Z];

        if offset == 0.0 {
            self.respond_info("Nothing to do: Z Offset is 0");
            return;
        }

        let written = format!("{:.3}", self.toolhead.endstop(Axis::Z) - offset);

        self.endstops_to_save[Z] = written.parse().unwrap_or_default();
        self.config.change().change(
            Z_STEPPER.to_owned(),
            Some(json!({POSITION_OF_THE_ENDSTOP: written})),
        );
        self.respond_info(&format!(
            "{Z_STEPPER}: {POSITION_OF_THE_ENDSTOP}: {written}\n\
             The SAVE_CONFIG command will update the printer config file\n\
             with the above and restart the printer."
        ));
    }

    pub(super) fn manage_mesh_profile(&mut self, command: &Command) -> Outcome {
        let asked = ["LOAD", "SAVE", "REMOVE"]
            .into_iter()
            .find_map(|action| Some((action, command.text(action)?)));
        let Some((action, profile)) = asked else {
            self.respond_info(&format!("Invalid syntax '{}'", command.line()));
            return DONE;
        };

        if profile.trim().is_empty() {
            return Err(Refusal::EmptyMeshParameter { name: action });
        }

        match action {
            "LOAD" if !self.mesh.change().load(profile) => {
                return Err(Refusal::UnknownMeshProfile {
                    name: profile.to_owned(),
                });
            }

            "LOAD" => {}

            "SAVE" if profile == DEFAULT_PROFILE => self
                .respond_info("Profile 'default' is reserved, please choose another profile name."),

            "SAVE" => self.save_mesh(profile),
            _ => self.remove_mesh(profile),
        }

        DONE
    }

    pub(super) fn save_mesh(&mut self, profile: &str) {
        if !self.mesh.change().save(profile) {
            self.respond_info(&format!(
                "Unable to save to profile [{profile}], the bed has not been probed"
            ));
            return;
        }

        let options = self
            .mesh
            .profiles()
            .get(profile)
            .map(Surface::written_options);

        self.config.change().change(mesh_section(profile), options);
        self.respond_info(&format!(
            "Bed Mesh state has been saved to profile [{profile}]\n\
             for the current session.  The SAVE_CONFIG command will\n\
             update the printer config file and restart the printer."
        ));
    }

    fn remove_mesh(&mut self, profile: &str) {
        if !self.mesh.change().remove(profile) {
            self.respond_info(&format!("No profile named [{profile}] to remove"));
            return;
        }

        self.config.change().change(mesh_section(profile), None);
        self.respond_info(&format!(
            "Profile [{profile}] removed from storage for this session.\n\
             The SAVE_CONFIG command will update the printer\n\
             configuration and restart the printer"
        ));
    }
}

fn asked_area(command: &Command) -> Result<Area, Refusal> {
    let configured = Area::CONFIGURED;

    Ok(Area {
        minimum: mesh_corner(command, "MESH_MIN")?.unwrap_or(configured.minimum),
        maximum: mesh_corner(command, "MESH_MAX")?.unwrap_or(configured.maximum),
        count: probe_count(command, "PROBE_COUNT")?.unwrap_or(configured.count),
    })
}

fn mesh_corner(command: &Command, name: &'static str) -> Result<Option<[f64; 2]>, Refusal> {
    let Some(text) = command.text(name) else {
        return Ok(None);
    };

    let numbers: Option<Vec<f64>> = text
        .split(',')
        .map(|number| {
            number
                .trim()
                .parse()
                .ok()
                .filter(|number: &f64| number.is_finite())
        })
        .collect();

    numbers
        .and_then(|numbers| numbers.try_into().ok())
        .map(Some)
        .ok_or(Refusal::UnparsableMeshParameter { name })
}

fn probe_count(command: &Command, name: &'static str) -> Result<Option<[u32; 2]>, Refusal> {
    let Some(text) = command.text(name) else {
        return Ok(None);
    };

    let numbers: Result<Vec<i64>, _> = text
        .split(',')
        .map(|number| number.trim().parse())
        .collect();
    let pair = match numbers.as_deref() {
        Ok([both]) => [*both; 2],
        Ok([across, along]) => [*across, *along],
        _ => return Err(Refusal::UnparsableMeshParameter { name }),
    };

    if pair.iter().any(|count| *count < i64::from(FEWEST_PROBES)) {
        return Err(Refusal::TooFewProbes {
            name,
            limit: FEWEST_PROBES,
        });
    }

    match pair.map(u32::try_from) {
        [Ok(across), Ok(along)] => Ok(Some([across, along])),
        _ => Err(Refusal::UnparsableMeshParameter { name }),
    }
}
