use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use crate::{command::Command, connection::Fields};

pub const START_PRINT: &str = "START_PRINT";
pub const END_PRINT: &str = "END_PRINT";
pub const LOAD_FILAMENT: &str = "LOAD_FILAMENT";

pub const CALL_REMOTE_METHOD: &str = "CALL_REMOTE_METHOD";

pub const NAMES: [&str; 4] = [START_PRINT, END_PRINT, LOAD_FILAMENT, CALL_REMOTE_METHOD];

const VARIABLE_PREFIX: &str = "variable_";

const METHOD: &str = "METHOD";

const START_PRINT_TEMPLATE: &str = "M140 S{params.BED_TEMP|default(bed_temp)}\n\
    G28\n\
    M190 S{params.BED_TEMP|default(bed_temp)}\n\
    M109 S{params.EXTRUDER_TEMP|default(extruder_temp)}\n\
    G92 E0";
const END_PRINT_TEMPLATE: &str = "TURN_OFF_HEATERS\nM107\nM84";
const LOAD_FILAMENT_TEMPLATE: &str = "SAVE_GCODE_STATE NAME=LOAD_FILAMENT\n\
    M83\n\
    G1 E{length} F300\n\
    RESTORE_GCODE_STATE NAME=LOAD_FILAMENT";
const CALL_REMOTE_METHOD_TEMPLATE: &str =
    "{action_call_remote_method(params.METHOD, **other_params)}";

#[derive(Clone, Debug, PartialEq)]
pub struct RemoteCall {
    pub method: String,
    pub params: Fields,
}

impl RemoteCall {
    pub fn made_by(name: &str, command: &Command) -> Option<Self> {
        if name != CALL_REMOTE_METHOD {
            return None;
        }

        Some(Self {
            method: command.text(METHOD)?.to_owned(),
            params: command
                .parameters()
                .iter()
                .filter(|(name, _)| *name != METHOD)
                .map(|(name, value)| (name.to_lowercase(), json!(value)))
                .collect(),
        })
    }
}

#[derive(Clone, Debug)]
pub struct Macros {
    variables: BTreeMap<&'static str, Map<String, Value>>,
}

impl Macros {
    pub fn sections() -> impl Iterator<Item = (String, Value)> {
        NAMES.into_iter().map(|name| {
            let mut options = Map::from_iter([("gcode".to_owned(), json!(template(name)))]);

            for (variable, value) in initial_variables(name) {
                options.insert(
                    format!("{VARIABLE_PREFIX}{variable}"),
                    Value::String(value.to_string()),
                );
            }

            (object_name(name), Value::Object(options))
        })
    }

    pub fn status(&self, name: &str) -> Option<Value> {
        self.variables.get(name).cloned().map(Value::Object)
    }

    pub fn set(&mut self, name: &str, variable: &str, value: Value) -> bool {
        let known = self
            .variables
            .get_mut(name)
            .and_then(|variables| variables.get_mut(variable));

        match known {
            Some(known) => {
                *known = value;
                true
            }

            None => false,
        }
    }

    pub fn has_variable(&self, name: &str, variable: &str) -> bool {
        self.variables
            .get(name)
            .is_some_and(|variables| variables.contains_key(variable))
    }

    pub fn expand(&self, name: &str, command: &Command) -> Option<String> {
        if name == CALL_REMOTE_METHOD {
            return Some(String::new());
        }

        let (name, variables) = self.variables.get_key_value(name)?;
        let mut script = template(name).to_owned();

        for (variable, value) in variables {
            let parameter = variable.to_uppercase();
            let value = value
                .as_str()
                .map_or_else(|| value.to_string(), str::to_owned);

            let chosen = command.text(&parameter).unwrap_or(&value);

            script = script
                .replace(
                    &format!("{{params.{parameter}|default({variable})}}"),
                    chosen,
                )
                .replace(&format!("{{{variable}}}"), &value);
        }

        Some(script)
    }
}

impl Default for Macros {
    fn default() -> Self {
        Self {
            variables: NAMES
                .into_iter()
                .map(|name| (name, initial_variables(name)))
                .collect(),
        }
    }
}

pub fn object_name(name: &str) -> String {
    format!("gcode_macro {name}")
}

fn template(name: &str) -> &'static str {
    match name {
        START_PRINT => START_PRINT_TEMPLATE,
        END_PRINT => END_PRINT_TEMPLATE,
        CALL_REMOTE_METHOD => CALL_REMOTE_METHOD_TEMPLATE,
        _ => LOAD_FILAMENT_TEMPLATE,
    }
}

fn initial_variables(name: &str) -> Map<String, Value> {
    let variables: &[(&str, i64)] = match name {
        START_PRINT => &[("bed_temp", 60), ("extruder_temp", 200)],
        LOAD_FILAMENT => &[("length", 50)],
        _ => &[],
    };

    variables
        .iter()
        .map(|(variable, value)| ((*variable).to_owned(), json!(value)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_macro_takes_its_parameters_and_falls_back_to_its_variables() {
        let mut macros = Macros::default();
        let mut command = Command::parse("START_PRINT BED_TEMP=80");

        command.read_options().unwrap();
        macros.set(START_PRINT, "extruder_temp", json!(230));

        assert_eq!(
            macros.expand(START_PRINT, &command).unwrap(),
            "M140 S80\nG28\nM190 S80\nM109 S230\nG92 E0"
        );
    }
}
