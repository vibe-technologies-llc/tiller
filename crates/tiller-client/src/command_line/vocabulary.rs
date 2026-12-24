use std::collections::BTreeMap;

use serde_json::Value;

use crate::{MacroParameter, Session};

const PRIVATE: char = '_';
const GCODE: &str = "gcode";
const LIST_OF_COMMANDS: &str = "commands";
const HELP_KLIPPER_FILLS_IN: &str = "G-Code macro";
const A_MACRO: &str = "A macro of this printer";
const A_COMMAND: &str = "A command of Klipper's";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Vocabulary {
    commands: Vec<KnownCommand>,
    typed: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KnownCommand {
    pub name: String,
    pub words: String,
    pub parameters: Vec<MacroParameter>,
}

impl KnownCommand {
    pub fn is_private(&self) -> bool {
        self.name.starts_with(PRIVATE)
    }

    fn of_klipper(name: &str, help: Option<&str>) -> Self {
        Self {
            name: name.to_owned(),
            words: help
                .filter(|help| !help.is_empty())
                .unwrap_or(A_COMMAND)
                .to_owned(),
            parameters: Vec::new(),
        }
    }
}

impl Vocabulary {
    pub fn of(session: &Session) -> Self {
        let printer = session.known().printer;
        let listed = printer
            .raw(GCODE)
            .and_then(|gcode| gcode.get(LIST_OF_COMMANDS)?.as_object())
            .into_iter()
            .flatten()
            .map(|(name, about)| (name.as_str(), about.get("help").and_then(Value::as_str)));
        let helped = session
            .help()
            .iter()
            .map(|(name, help)| (name.as_str(), Some(help.as_str())));

        let mut commands: BTreeMap<String, KnownCommand> = listed
            .chain(helped)
            .map(|(name, help)| (name.to_owned(), KnownCommand::of_klipper(name, help)))
            .collect();

        for known in printer.macros() {
            let name = known.name.to_uppercase();
            let help = commands
                .get(&name)
                .map(|command| command.words.clone())
                .filter(|words| words != HELP_KLIPPER_FILLS_IN && words != A_COMMAND);
            let words = known
                .description
                .clone()
                .or(help)
                .unwrap_or_else(|| A_MACRO.to_owned());

            commands.insert(
                name.clone(),
                KnownCommand {
                    name,
                    words,
                    parameters: known.parameters.clone(),
                },
            );
        }

        Self {
            commands: commands.into_values().collect(),
            typed: session.console().typed().map(str::to_owned).collect(),
        }
    }

    pub fn example() -> Self {
        let parameter = |name: &str, default: Option<&str>| MacroParameter {
            name: name.to_owned(),
            default: default.map(str::to_owned),
        };
        let mut start = KnownCommand::of_klipper("START_PRINT", Some("Heat up, mesh and purge"));

        start.parameters = vec![
            parameter("BED", Some("60")),
            parameter("EXTRUDER", Some("215")),
            parameter("MATERIAL", None),
        ];

        Self {
            commands: vec![
                KnownCommand::of_klipper("BED_MESH_CALIBRATE", Some("Perform Mesh Bed Leveling")),
                KnownCommand::of_klipper(
                    "BED_MESH_CLEAR",
                    Some("Clear the Mesh so no z-adjustment is made"),
                ),
                KnownCommand::of_klipper(
                    "BED_MESH_PROFILE",
                    Some("Bed Mesh Persistent Storage management"),
                ),
                KnownCommand::of_klipper("G28", None),
                KnownCommand::of_klipper("PRINT_END", Some("Cool down and park")),
                start,
                KnownCommand::of_klipper("_PARK", None),
            ],
            typed: vec!["G28".to_owned(), "BED_MESH_CALIBRATE".to_owned()],
        }
    }

    pub(crate) fn commands(&self) -> &[KnownCommand] {
        &self.commands
    }

    pub(super) fn command(&self, name: &str) -> Option<&KnownCommand> {
        self.commands
            .iter()
            .find(|command| command.name.eq_ignore_ascii_case(name))
    }

    pub(super) fn typed(&self) -> &[String] {
        &self.typed
    }
}
