use tiller_client::Action;

use crate::{ShownButton, connection::View};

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
