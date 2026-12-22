use super::{
    Klippy,
    jobs::{DONE, Job, Outcome},
};
use crate::{
    command::Command, heater::HeaterName, literal::parse_literal, macros::NAMES,
    mesh::DEFAULT_PROFILE, refusal::Refusal,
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
        job.run_next(Self::probing_steps(profile.to_owned()));

        DONE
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

        self.config
            .change(mesh_section(profile), self.mesh.options_to_save(profile));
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

fn mesh_section(profile: &str) -> String {
    format!("bed_mesh {profile}")
}
