use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};
use tiller_gcode::{
    check::{Printer, Tests},
    language::{OwnInstruction, OwnParameter, Reference},
};

use crate::{Changes, Session, Topic, Vocabulary};

const CONFIGFILE: &str = "configfile";
const GCODE: &str = "gcode";

#[derive(Debug)]
pub struct EditorKnowledge {
    pub(super) reference: Reference,
    pub(super) printer: Printer,
    pub(super) tests: Tests,
    pub(super) vocabulary: Vocabulary,
    pub(super) names: BTreeSet<String>,
    pub(super) sections: BTreeMap<String, Vec<String>>,
}

impl Default for EditorKnowledge {
    fn default() -> Self {
        Self {
            reference: Reference::new([]),
            printer: Printer::unknown(),
            tests: Tests::default(),
            vocabulary: Vocabulary::default(),
            names: BTreeSet::new(),
            sections: BTreeMap::new(),
        }
    }
}

impl EditorKnowledge {
    pub fn of(session: &Session) -> Self {
        let known = session.known().printer;

        let macros = known.macros().iter().map(|known| OwnInstruction {
            name: known.name.clone(),
            help: known.description.clone(),
            parameters: known
                .parameters
                .iter()
                .map(|parameter| OwnParameter {
                    name: parameter.name.clone(),
                    default: parameter.default.clone(),
                })
                .collect(),
        });

        let nothing = json!({});
        let settings = known
            .raw(CONFIGFILE)
            .and_then(|configfile| configfile.get("settings"))
            .unwrap_or(&nothing);
        let names: BTreeSet<_> = known
            .raw(GCODE)
            .and_then(|gcode| gcode.get("commands").and_then(Value::as_object))
            .into_iter()
            .flatten()
            .map(|(name, _)| name.to_uppercase())
            .collect();

        let printer = Printer::from_settings(settings);

        Self {
            reference: Reference::new(macros),
            printer: if names.is_empty() {
                printer.with_help(session.help().keys())
            } else {
                printer.with_every_instruction(&names)
            },
            tests: session.settings().tests(),
            vocabulary: Vocabulary::of(session),
            names,
            sections: settings
                .as_object()
                .into_iter()
                .flatten()
                .map(|(name, section)| {
                    let options = section
                        .as_object()
                        .into_iter()
                        .flat_map(|options| options.keys().cloned())
                        .collect();
                    (name.clone(), options)
                })
                .collect(),
        }
    }

    pub fn is_outdated_by(changes: &Changes) -> bool {
        [Topic::Phase, Topic::Klippy, Topic::Settings]
            .into_iter()
            .any(|topic| changes.is_about(topic))
            || changes.touches(CONFIGFILE)
            || changes.touches(GCODE)
    }

    pub(super) fn has(&self, instruction: &str) -> bool {
        self.names.is_empty() || self.names.contains(instruction)
    }
}
