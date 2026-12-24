use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::Value;

use super::limits::Limits;

const MACRO: &str = "gcode_macro";

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Printer {
    pub(super) limits: Option<Limits>,
    pub(super) macros: BTreeMap<String, Option<String>>,
    pub(super) renamed: BTreeMap<String, String>,
    names: BTreeSet<String>,
    has_every_name: bool,
}

impl Printer {
    pub fn unknown() -> Self {
        Self::default()
    }

    pub fn from_settings(settings: &Value) -> Self {
        let mut printer = Self {
            limits: Limits::from_settings(settings),
            ..Self::default()
        };

        for (section, options) in settings.as_object().into_iter().flatten() {
            let Some(name) = section
                .strip_prefix(MACRO)
                .filter(|name| name.starts_with(' '))
                .map(|name| name.trim().to_uppercase())
            else {
                continue;
            };

            let option = |option: &str| options.get(option).and_then(Value::as_str);

            if let Some(renamed) = option("rename_existing") {
                printer
                    .renamed
                    .insert(renamed.trim().to_uppercase(), name.clone());
            }

            printer
                .macros
                .insert(name, option("gcode").map(str::to_owned));
        }

        printer
    }

    #[must_use]
    pub fn with_help(mut self, names: impl IntoIterator<Item = impl AsRef<str>>) -> Self {
        self.names
            .extend(names.into_iter().map(|name| name.as_ref().to_uppercase()));
        self
    }

    #[must_use]
    pub fn with_every_instruction(self, names: impl IntoIterator<Item = impl AsRef<str>>) -> Self {
        let mut printer = self.with_help(names);

        printer.has_every_name = !printer.names.is_empty();
        printer
    }

    pub fn limits(&self) -> Option<&Limits> {
        self.limits.as_ref()
    }

    pub fn is_known(&self) -> bool {
        self.limits.is_some()
    }

    pub(super) fn has_macro(&self, name: &str) -> bool {
        self.macros.contains_key(name)
    }

    pub(super) fn knows(&self, name: &str) -> bool {
        self.has_macro(name) || self.renamed.contains_key(name) || self.names.contains(name)
    }

    pub(super) fn surely_lacks(&self, name: &str) -> bool {
        self.has_every_name && !self.knows(name)
    }

    pub(super) fn may_know(&self, name: &str) -> bool {
        self.knows(name) || (!self.is_known() && !self.has_every_name)
    }

    pub(super) fn names(&self) -> impl Iterator<Item = &str> {
        self.macros
            .keys()
            .chain(self.renamed.keys())
            .chain(&self.names)
            .map(String::as_str)
    }
}
