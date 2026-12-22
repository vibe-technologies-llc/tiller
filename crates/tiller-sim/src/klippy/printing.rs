use serde_json::{Map, Value};
use tiller_protocol::objects::JobState;

use super::{
    Klippy,
    jobs::{DONE, Outcome},
};
use crate::{command::Command, refusal::Refusal};

const PAUSE_STATE: &str = "PAUSE_STATE";
const RECOVERY_SPEED: f64 = 50.0;

impl Klippy {
    pub(super) fn print_file(&mut self, command: &Command) -> Outcome {
        if self.sd.is_active() {
            return Err(Refusal::SdBusy);
        }

        self.forget_file();

        let named = command.required("FILENAME")?;

        if named.is_empty() {
            return Err(Refusal::Internal {
                command: command.name().to_owned(),
            });
        }

        let filename = named.strip_prefix('/').unwrap_or(named);
        let size = self.sd.open(filename)?;

        self.respond(format!("File opened:{filename} Size:{size}"));
        self.respond("File selected");
        self.stats.load(filename);
        self.start_sd();

        DONE
    }

    pub(super) fn reset_file(&mut self) -> Outcome {
        if self.sd.is_in_line() {
            return Err(Refusal::ResetFromSdCard);
        }

        self.forget_file();

        DONE
    }

    pub(super) fn send_pause(&mut self) {
        if self.pauses.is_pause_sent {
            return;
        }

        self.pauses.is_pause_sent = true;
        self.pauses.is_sd_paused = self.sd.is_active();

        if self.pauses.is_sd_paused {
            self.pause_sd();
        } else {
            self.respond_info("action:paused");
        }
    }

    pub(super) fn pause(&mut self) {
        if self.pauses.is_paused {
            self.respond_info("Print already paused");
            return;
        }

        self.send_pause();
        self.moves.save(PAUSE_STATE);
        self.pauses.is_paused = true;
    }

    pub(super) fn resume(&mut self, command: &Command) -> Outcome {
        if !self.pauses.is_paused {
            self.respond_info("Print is not paused, resume aborted");
            return DONE;
        }

        let speed = command
            .number_above("VELOCITY", 0.0)?
            .unwrap_or(RECOVERY_SPEED);
        let saved = self.moves.restore(PAUSE_STATE)?;

        let wait = self.go(saved, speed)?;

        if self.pauses.is_sd_paused {
            if self.sd.is_active() {
                return Err(Refusal::SdBusy);
            }

            self.start_sd();
        } else {
            self.respond_info("action:resumed");
        }

        self.clear_pause();

        Ok(wait)
    }

    pub(super) fn clear_pause(&mut self) {
        self.pauses.is_paused = false;
        self.pauses.is_pause_sent = false;
    }

    pub(super) fn cancel(&mut self) {
        if self.sd.is_active() || self.pauses.is_sd_paused {
            if self.sd.has_file() {
                self.pause_sd();
                self.stats.finish(JobState::Cancelled, "", self.now);
            }

            self.sd.eject();
        } else {
            self.respond_info("action:cancel");
        }

        self.clear_pause();
    }

    pub(super) fn set_progress(&mut self, command: &Command) -> Outcome {
        if let Some(percent) = command.number("P")? {
            self.display.set_progress(percent, self.now);
        }

        DONE
    }

    pub(super) fn set_layers(&mut self, command: &Command) -> Outcome {
        self.stats.set_layers(
            command.count("TOTAL_LAYER")?,
            command.count("CURRENT_LAYER")?,
        );

        DONE
    }

    pub(super) fn define_object(&mut self, command: &Command) -> Outcome {
        if command.text("RESET").is_some_and(|reset| !reset.is_empty()) {
            self.forget_objects();
            return DONE;
        }

        let name = command.text("NAME").unwrap_or_default().to_uppercase();

        if name.is_empty() {
            let known = match command.text("JSON") {
                Some(_) => self.exclusion.objects_as_json(),
                None => self.exclusion.object_names(),
            };

            self.respond_info(&format!("Known objects: {known}"));
            return DONE;
        }

        let mut definition = Map::new();

        for (parameter, text) in command.parameters() {
            let (field, value) = match parameter.as_str() {
                "NAME" => ("name", Value::String(name.clone())),
                "CENTER" => ("center", parse_json(command, &format!("[{text}]"))?),
                "POLYGON" => ("polygon", parse_json(command, text)?),
                other => (other, Value::String(text.clone())),
            };

            definition.insert(field.to_owned(), value);
        }

        self.exclusion.define(definition);

        DONE
    }

    pub(super) fn start_object(&mut self, command: &Command) -> Outcome {
        self.exclusion
            .start(&command.required("NAME")?.to_uppercase());

        DONE
    }

    pub(super) fn end_object(&mut self, command: &Command) {
        let name = command.text("NAME").map(str::to_uppercase);
        let current = self.exclusion.end();

        if current.is_none() && self.exclusion.has_exclusions() {
            self.respond_info("EXCLUDE_OBJECT_END called, but no object is currently active");
        } else if let Some(name) = name
            && current.as_ref() != Some(&name)
        {
            let current = current.as_deref().unwrap_or("None");

            self.respond_info(&format!(
                "EXCLUDE_OBJECT_END NAME={name} does not match the current object NAME={current}"
            ));
        }
    }

    pub(super) fn exclude_object(&mut self, command: &Command) -> Outcome {
        let is_given = |parameter| command.text(parameter).is_some_and(|text| !text.is_empty());
        let name = command.text("NAME").unwrap_or_default().to_uppercase();

        if is_given("RESET") {
            if name.is_empty() {
                self.exclusion.include_all();
            } else {
                self.respond_info(&format!("Unexcluding object {name}"));
                self.exclusion.include(&name);
            }
        } else if !name.is_empty() {
            if !self.exclusion.is_excluded(&name) {
                self.exclude(&name);
            }
        } else if is_given("CURRENT") {
            let current = self
                .exclusion
                .current()
                .ok_or(Refusal::NoCurrentObject)?
                .to_owned();

            self.exclude(&current);
        } else {
            let excluded = self.exclusion.excluded_names();

            self.respond_info(&format!("Excluded objects: {excluded}"));
        }

        DONE
    }

    fn exclude(&mut self, name: &str) {
        self.respond_info(&format!("Excluding object {name}"));
        self.exclusion.exclude(name);
    }

    fn start_sd(&mut self) {
        self.sd.start();
        self.stats.start(self.now);
        self.pauses.is_sd_paused = false;
    }

    fn pause_sd(&mut self) {
        if !self.sd.is_active() {
            return;
        }

        self.sd.ask_to_pause();

        if !self.sd.is_in_line() {
            self.stop_sd();
        }
    }

    fn forget_file(&mut self) {
        self.pause_sd();
        self.sd.eject();
        self.stats.load("");
        self.forget_objects();
    }

    fn forget_objects(&mut self) {
        self.exclusion.reset();
        self.forget_last_move();
    }
}

fn parse_json(command: &Command, text: &str) -> Result<Value, Refusal> {
    serde_json::from_str(text).map_err(|_| Refusal::Internal {
        command: command.name().to_owned(),
    })
}
