use crate::{Action, Macro, MacroArgument, MacroParameter, action::fitting_argument};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MacroForm {
    name: String,
    fields: Vec<Field>,
    is_open: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Field {
    parameter: MacroParameter,
    typed: String,
}

impl MacroForm {
    pub fn of(known: &Macro) -> Self {
        Self {
            name: known.name.clone(),
            fields: known
                .parameters
                .iter()
                .map(|parameter| Field {
                    parameter: parameter.clone(),
                    typed: String::new(),
                })
                .collect(),
            is_open: false,
        }
    }

    pub fn is_open(&self) -> bool {
        self.is_open
    }

    pub fn turn_over(&mut self) {
        self.is_open = !self.is_open;
    }

    pub fn typed(&mut self, index: usize, text: String) {
        if let Some(field) = self.fields.get_mut(index) {
            field.typed = text;
        }
    }

    pub fn text(&self, index: usize) -> &str {
        self.fields
            .get(index)
            .map_or("", |field| field.typed.as_str())
    }

    pub fn has_a_problem(&self) -> bool {
        (0..self.fields.len()).any(|index| self.problem(index).is_some())
    }

    pub fn problem(&self, index: usize) -> Option<String> {
        let field = self.fields.get(index)?;

        fitting_argument(&self.name, &field.parameter.name, &field.typed)
            .err()
            .map(|reason| reason.to_string())
    }

    pub fn run_as_seen(&self) -> Action {
        if self.is_open {
            return self.run();
        }

        Action::RunMacro {
            name: self.name.clone(),
            arguments: Vec::new(),
        }
    }

    pub fn run(&self) -> Action {
        Action::RunMacro {
            name: self.name.clone(),
            arguments: self
                .fields
                .iter()
                .filter(|field| !field.typed.trim().is_empty())
                .map(|field| MacroArgument {
                    name: field.parameter.name.clone(),
                    value: field.typed.clone(),
                })
                .collect(),
        }
    }
}

impl Macro {
    pub fn takes_parameters(&self) -> bool {
        !self.parameters.is_empty()
    }
}

impl MacroParameter {
    pub fn placeholder(&self) -> String {
        self.default.clone().unwrap_or_default()
    }
}
