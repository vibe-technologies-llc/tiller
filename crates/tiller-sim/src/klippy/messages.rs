use super::{
    Klippy,
    jobs::{DONE, Outcome},
};
use crate::{command::Command, refusal::Refusal, version::SOFTWARE_VERSION};

const DEFAULT_PREFIX: &str = "echo:";

impl Klippy {
    pub(super) fn report_position(&mut self) {
        let [x, y, z, e] = self.moves.gcode_position();

        self.respond(format!("X:{x:.3} Y:{y:.3} Z:{z:.3} E:{e:.3}"));
    }

    pub(super) fn report_version(&mut self) {
        self.respond_info(&format!(
            "FIRMWARE_NAME:Klipper FIRMWARE_VERSION:{SOFTWARE_VERSION}"
        ));
    }

    pub(super) fn report_help(&mut self) {
        let warning = (!self.is_ready())
            .then(|| "Printer is not ready - not all commands available.".to_owned());

        let lines: Vec<String> = warning
            .into_iter()
            .chain(["Available extended commands:".to_owned()])
            .chain(
                self.available_help()
                    .into_iter()
                    .map(|(name, help)| format!("{name:<10}: {help}")),
            )
            .collect();

        self.respond_info(&lines.join("\n"));
    }

    pub(super) fn echo(&mut self, command: &Command) {
        let message = command.raw_parameters_after("M118");

        self.respond(format!("{DEFAULT_PREFIX} {message}"));
    }

    pub(super) fn answer_back(&mut self, command: &Command) -> Outcome {
        let kind = command.text("TYPE").map(str::to_lowercase);
        let (prefix, separator) = match kind.as_deref() {
            None | Some("echo") => (DEFAULT_PREFIX, " "),
            Some("echo_no_space") => (DEFAULT_PREFIX, ""),
            Some("command") => ("//", " "),
            Some("error") => ("!!", " "),

            Some(unknown) => {
                return Err(Refusal::UnknownRespondType {
                    kind: unknown.to_owned(),
                });
            }
        };

        let prefix = command.text("PREFIX").unwrap_or(prefix);
        let message = command.text("MSG").unwrap_or_default();

        self.respond(format!("{prefix}{separator}{message}"));

        DONE
    }
}
