use serde_json::{Map, Value, json};

use crate::{
    command::Command,
    connection::Fields,
    include::{IncludedMacro, OBJECT_PREFIX, VARIABLE_PREFIX},
};

pub const START_PRINT: &str = "START_PRINT";
pub const END_PRINT: &str = "END_PRINT";
pub const LOAD_FILAMENT: &str = "LOAD_FILAMENT";

pub const CALL_REMOTE_METHOD: &str = "CALL_REMOTE_METHOD";

const NAMES: [&str; 4] = [START_PRINT, END_PRINT, LOAD_FILAMENT, CALL_REMOTE_METHOD];

const HELP: &str = "G-Code macro";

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
struct Macro {
    name: String,
    help: String,
    options: Map<String, Value>,
    variables: Map<String, Value>,
}

impl Macro {
    fn of_the_simulator(name: &str) -> Self {
        let variables = initial_variables(name);
        let mut options = Map::from_iter([("gcode".to_owned(), json!(template(name)))]);

        for (variable, value) in &variables {
            options.insert(
                format!("{VARIABLE_PREFIX}{variable}"),
                Value::String(value.to_string()),
            );
        }

        Self {
            name: name.to_owned(),
            help: HELP.to_owned(),
            options,
            variables,
        }
    }

    fn included(section: &IncludedMacro) -> Self {
        Self {
            name: section.name.clone(),
            help: section
                .options
                .get("description")
                .cloned()
                .unwrap_or_else(|| HELP.to_owned()),
            options: section
                .options
                .iter()
                .map(|(option, text)| (option.clone(), json!(text)))
                .collect(),
            variables: section.variables.clone(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Macros(Vec<Macro>);

impl Macros {
    pub fn with(included: &[IncludedMacro]) -> Self {
        let own = NAMES.into_iter().map(Macro::of_the_simulator);

        Self(own.chain(included.iter().map(Macro::included)).collect())
    }

    pub fn sections(&self) -> impl Iterator<Item = (String, Value)> {
        self.0
            .iter()
            .map(|known| (object_name(&known.name), known.options.clone().into()))
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(|known| known.name.as_str())
    }

    pub fn help(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0
            .iter()
            .map(|known| (known.name.as_str(), known.help.as_str()))
    }

    pub fn status(&self, object: &str) -> Option<Value> {
        self.find(object.strip_prefix(OBJECT_PREFIX)?)
            .map(|known| known.variables.clone().into())
    }

    pub fn set(&mut self, name: &str, variable: &str, value: Value) -> bool {
        let known = self
            .0
            .iter_mut()
            .find(|known| known.name == name)
            .and_then(|known| known.variables.get_mut(variable));

        match known {
            Some(known) => {
                *known = value;
                true
            }

            None => false,
        }
    }

    pub fn has_variable(&self, name: &str, variable: &str) -> bool {
        self.find(name)
            .is_some_and(|known| known.variables.contains_key(variable))
    }

    pub fn expand(&self, name: &str, command: &Command) -> Option<String> {
        let known = self.find(name)?;

        if name == CALL_REMOTE_METHOD || !NAMES.contains(&name) {
            return Some(String::new());
        }

        let mut script = template(name).to_owned();

        for (variable, value) in &known.variables {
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

    fn find(&self, name: &str) -> Option<&Macro> {
        self.0.iter().find(|known| known.name == name)
    }
}

impl Default for Macros {
    fn default() -> Self {
        Self::with(&[])
    }
}

fn object_name(name: &str) -> String {
    format!("{OBJECT_PREFIX}{name}")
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
