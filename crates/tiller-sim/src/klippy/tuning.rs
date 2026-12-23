use super::{
    Departure, Event, Klippy,
    jobs::{DONE, Job, Outcome},
};
use crate::{
    command::Command,
    config_file::mesh_section,
    heater::HeaterName,
    led::{CHAIN_COUNT, Color, LED},
    literal::parse_literal,
    macros::NAMES,
    mesh::{
        ADAPTIVE_MARGIN, Adaptation, DEFAULT_PROFILE, Grid, MESH_MAXIMUM, MESH_MINIMUM,
        PROBES_PER_AXIS, Surface,
    },
    refusal::Refusal,
    toolhead::LONGEST_SMOOTH_TIME,
};

const FAN_FULL: f64 = 255.0;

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
        command.choice("PIN", &["caselight"])?;

        self.outputs.caselight = command
            .number_within("VALUE", 0.0, 1.0)?
            .ok_or(Refusal::PinWithoutValue)?;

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
        let name = command.choice("MACRO", &NAMES)?;
        let variable = command.required("VARIABLE")?;
        let text = command.required("VALUE")?;

        if !self.macros.has_variable(name, variable) {
            return Err(Refusal::UnknownVariable {
                name: variable.to_owned(),
            });
        }

        let value = parse_literal(text).ok_or_else(|| Refusal::NotALiteral {
            value: text.to_owned(),
            line: command.line().to_owned(),
        })?;

        self.macros.set(name, variable, value);

        DONE
    }

    pub(super) fn calibrate_mesh(&mut self, command: &Command, job: &mut Job) -> Outcome {
        let profile = command.text("PROFILE").unwrap_or(DEFAULT_PROFILE);

        if profile.trim().is_empty() {
            return Err(Refusal::EmptyMeshParameter { name: "PROFILE" });
        }

        self.mesh.begin_calibration();

        let steps = match self.adapted_grid(command)? {
            Some(grid) => Self::probing_steps(grid, None),
            None => Self::probing_steps(Grid::whole_bed()?, Some(profile.to_owned())),
        };

        job.run_next(steps);

        DONE
    }

    fn adapted_grid(&mut self, command: &Command) -> Result<Option<Grid>, Refusal> {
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
            .and_then(|outline| Adaptation::around(&outline, margin))
            .ok_or_else(|| Refusal::Internal {
                command: command.name().to_owned(),
            })?;

        self.report_adaptation(adaptation);

        Grid::over(adaptation.minimum, adaptation.maximum, adaptation.count).map(Some)
    }

    fn report_adaptation(&mut self, adaptation: Adaptation) {
        let [lowest_x, lowest_y] = MESH_MINIMUM;
        let [highest_x, highest_y] = MESH_MAXIMUM;
        let [ratio_x, ratio_y] = adaptation.ratio;
        let [across, along] = adaptation.count;

        self.respond_info(&format!(
            "Original mesh bounds: (({lowest_x:?}, {lowest_y:?}),({highest_x:?}, {highest_y:?}))"
        ));
        self.respond_info(&format!(
            "Original probe count: ({PROBES_PER_AXIS},{PROBES_PER_AXIS})"
        ));
        self.respond_info(&format!(
            "Adapted mesh bounds: ({:?},{:?})",
            adaptation.minimum, adaptation.maximum
        ));
        self.respond_info(&format!("Ratio: ({ratio_x:?}, {ratio_y:?})"));
        self.respond_info(&format!("Adapted probe count: ({across},{along})"));
    }

    pub(super) fn save_config(&mut self, job: &mut Job) -> Outcome {
        if self.mesh.profiles().is_empty() {
            return DONE;
        }

        if self.is_config_protected {
            return Err(Refusal::ConfigNotWritten);
        }

        self.events.push(Event::Saved(self.mesh.profiles().clone()));
        self.leave(Departure::Restart, job)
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
            "LOAD" if !self.mesh.load(profile) => {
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
        if !self.mesh.save(profile) {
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

        self.config.change(mesh_section(profile), options);
        self.respond_info(&format!(
            "Bed Mesh state has been saved to profile [{profile}]\n\
             for the current session.  The SAVE_CONFIG command will\n\
             update the printer config file and restart the printer."
        ));
    }

    fn remove_mesh(&mut self, profile: &str) {
        if !self.mesh.remove(profile) {
            self.respond_info(&format!("No profile named [{profile}] to remove"));
            return;
        }

        self.config.change(mesh_section(profile), None);
        self.respond_info(&format!(
            "Profile [{profile}] removed from storage for this session.\n\
             The SAVE_CONFIG command will update the printer\n\
             configuration and restart the printer"
        ));
    }
}
