use std::sync::Arc;

use minijinja::{Environment, Error, ErrorKind, syntax::SyntaxConfig, value::Serde};
use parking_lot::Mutex;
use serde::Deserialize;
use serde_json::{Map, Value};
use tiller_macros::PURGE;

use crate::{
    printer::{Call, Printer},
    section::MacroSection,
};

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Rendered {
    pub gcode: Vec<String>,
    pub messages: Vec<String>,
    pub refusal: Option<String>,
}

impl Rendered {
    pub fn purged(&self) -> bool {
        !self.gcode.is_empty()
    }

    pub fn says(&self, words: &str) -> bool {
        self.messages.iter().any(|message| message.contains(words))
    }
}

pub fn render(printer: &Printer, call: &Call) -> Rendered {
    let section = MacroSection::read(PURGE);
    let messages = Arc::new(Mutex::new(Vec::new()));
    let refusal = Arc::new(Mutex::new(None));

    let mut environment = Environment::new();

    environment.set_syntax(
        SyntaxConfig::builder()
            .block_delimiters("{%", "%}")
            .variable_delimiters("{", "}")
            .build()
            .unwrap(),
    );
    environment.add_function("action_respond_info", {
        let messages = Arc::clone(&messages);

        move |message: String| {
            messages.lock().push(message);
            ""
        }
    });
    environment.add_function("action_raise_error", {
        let refusal = Arc::clone(&refusal);

        move |message: String| {
            *refusal.lock() = Some(message);
            Err::<String, _>(Error::new(ErrorKind::InvalidOperation, "refused"))
        }
    });

    let mut context: Map<String, Value> = section.variables().into_iter().collect();

    context.extend(call.variables.clone());
    context.insert("printer".to_owned(), printer.status());
    context.insert(
        "params".to_owned(),
        serde_json::to_value(&call.params).unwrap(),
    );

    let output = environment.render_str(section.gcode(), Serde(context));
    let refusal = refusal.lock().take();
    let messages = std::mem::take(&mut *messages.lock());

    let text = match output {
        Ok(text) => text,
        Err(_) if refusal.is_some() => String::new(),
        Err(error) => panic!("the template failed: {error:#}"),
    };

    Rendered {
        gcode: text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(str::to_owned)
            .collect(),
        messages,
        refusal,
    }
}
