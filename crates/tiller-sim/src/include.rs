use std::collections::BTreeMap;

use serde_json::{Map, Value};

use crate::{SimError, literal::parse_literal};

pub const OBJECT_PREFIX: &str = "gcode_macro ";
pub const VARIABLE_PREFIX: &str = "variable_";

#[derive(Clone, Debug)]
pub struct IncludedMacro {
    pub name: String,
    pub options: BTreeMap<String, String>,
    pub variables: Map<String, Value>,
}

impl IncludedMacro {
    pub fn read_all(config: &str) -> Result<Vec<Self>, SimError> {
        let mut found: Vec<Self> = Vec::new();
        let mut current = String::new();

        for line in config.lines() {
            if let Some(section) = line
                .strip_prefix('[')
                .and_then(|line| line.strip_suffix(']'))
            {
                found.push(Self::named(section)?);
                continue;
            }

            let Some(section) = found.last_mut() else {
                return Err(SimError::OptionOutsideASection {
                    line: line.to_owned(),
                });
            };

            if line.is_empty() || line.starts_with(char::is_whitespace) {
                let value = section.options.entry(current.clone()).or_default();

                value.push('\n');
                value.push_str(line.trim_end());
                continue;
            }

            let (option, value) =
                line.split_once([':', '='])
                    .ok_or_else(|| SimError::OptionWithoutAValue {
                        line: line.to_owned(),
                    })?;

            option.trim().clone_into(&mut current);
            section
                .options
                .insert(current.clone(), value.trim().to_owned());
        }

        for section in &mut found {
            section.read_variables()?;
        }

        Ok(found)
    }

    fn named(section: &str) -> Result<Self, SimError> {
        let name = section
            .strip_prefix(OBJECT_PREFIX)
            .ok_or_else(|| SimError::NotAMacro {
                section: section.to_owned(),
            })?;

        Ok(Self {
            name: name.to_owned(),
            options: BTreeMap::new(),
            variables: Map::new(),
        })
    }

    fn read_variables(&mut self) -> Result<(), SimError> {
        for (option, text) in &self.options {
            let Some(variable) = option.strip_prefix(VARIABLE_PREFIX) else {
                continue;
            };

            let value = parse_literal(text).ok_or_else(|| SimError::VariableNotALiteral {
                variable: variable.to_owned(),
                value: text.clone(),
            })?;

            self.variables.insert(variable.to_owned(), value);
        }

        Ok(())
    }
}
