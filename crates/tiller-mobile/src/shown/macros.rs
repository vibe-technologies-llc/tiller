use tiller_client::{Action, MacroForm};

use crate::{PrinterAction, ShownButton, connection::View};

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownMacro {
    pub name: String,
    pub description: Option<String>,
    pub parameters: Vec<ShownParameter>,
    pub run: ShownButton,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownParameter {
    pub name: String,
    pub usual: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct PrinterMacroField {
    pub parameter: String,
    pub typed: String,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownMacroRun {
    pub problems: Vec<Option<String>>,
    pub action: Option<PrinterAction>,
}

impl ShownMacroRun {
    pub(crate) fn of(view: &View, name: &str, fields: &[PrinterMacroField]) -> Option<Self> {
        let known = view
            .printer()
            .macros()
            .iter()
            .find(|known| known.name == name)?;
        let mut form = MacroForm::of(known);

        for (index, parameter) in known.parameters.iter().enumerate() {
            let typed = fields
                .iter()
                .find(|field| field.parameter == parameter.name)
                .map_or_default(|field| field.typed.clone());

            form.typed(index, typed);
        }

        Some(Self {
            problems: (0..known.parameters.len())
                .map(|index| form.problem(index))
                .collect(),
            action: (!form.has_a_problem()).then(|| form.run().into()),
        })
    }
}

impl ShownMacro {
    pub(crate) fn all(view: &View) -> Vec<Self> {
        view.printer()
            .macros()
            .iter()
            .filter(|known| !known.is_hidden)
            .map(|known| Self {
                name: known.name.clone(),
                description: known.description.clone(),
                parameters: known
                    .parameters
                    .iter()
                    .map(|parameter| ShownParameter {
                        name: parameter.name.clone(),
                        usual: parameter.default.clone(),
                    })
                    .collect(),
                run: view.button(Action::RunMacro {
                    name: known.name.clone(),
                    arguments: Vec::new(),
                }),
            })
            .collect()
    }
}
