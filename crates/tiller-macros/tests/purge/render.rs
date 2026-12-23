use std::{cell::RefCell, collections::BTreeMap, sync::LazyLock};

use minijinja::{Environment, Error, ErrorKind, syntax::SyntaxConfig, value::Serde};
use serde::Deserialize;
use serde_json::{Map, Value, json};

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
    render_macro("TILLER_PURGE", printer, call)
}

pub fn render_mesh(printer: &Printer, call: &Call) -> Rendered {
    render_macro("TILLER_MESH", printer, call)
}

pub fn render_park(printer: &Printer, call: &Call) -> Rendered {
    let parked = render_macro("TILLER_PARK", printer, call);
    let [line] = parked.gcode.as_slice() else {
        panic!("one line was expected: {parked:?}");
    };

    let params = line
        .strip_prefix("TILLER_PURGE ")
        .unwrap()
        .split(' ')
        .map(|word| {
            let (name, value) = word.split_once('=').unwrap();
            (name.to_owned(), value.to_owned())
        })
        .collect();

    render(
        printer,
        &Call {
            params,
            variables: call.variables.clone(),
        },
    )
}

struct Purge {
    environment: Environment<'static>,
    variables: BTreeMap<String, BTreeMap<String, Value>>,
}

static PURGE_FILE: LazyLock<Vec<MacroSection>> =
    LazyLock::new(|| MacroSection::read_all(tiller_macros::PURGE));

static COMPILED: LazyLock<Purge> = LazyLock::new(|| {
    let mut environment = Environment::new();

    environment.set_syntax(
        SyntaxConfig::builder()
            .block_delimiters("{%", "%}")
            .variable_delimiters("{", "}")
            .build()
            .unwrap(),
    );
    environment.add_function("action_respond_info", |message: String| {
        SAID.with_borrow_mut(|said| said.messages.push(message));
        ""
    });
    environment.add_function("action_raise_error", |message: String| {
        SAID.with_borrow_mut(|said| said.refusal = Some(message));
        Err::<String, _>(Error::new(ErrorKind::InvalidOperation, "refused"))
    });

    for section in PURGE_FILE.iter() {
        environment
            .add_template(&section.name, section.gcode())
            .unwrap();
    }

    Purge {
        environment,
        variables: PURGE_FILE
            .iter()
            .map(|section| (section.name.clone(), section.variables()))
            .collect(),
    }
});

#[derive(Default)]
struct Said {
    messages: Vec<String>,
    refusal: Option<String>,
}

thread_local! {
    static SAID: RefCell<Said> = RefCell::default();
}

pub fn render_macro(name: &str, printer: &Printer, call: &Call) -> Rendered {
    let mut purge_variables = COMPILED.variables["TILLER_PURGE"].clone();

    purge_variables.extend(call.variables.clone());

    let mut status = printer.status();

    status["gcode_macro TILLER_PURGE"] = json!(purge_variables);

    let mut context: Map<String, Value> = if name == "TILLER_PURGE" {
        purge_variables.into_iter().collect()
    } else {
        COMPILED.variables[name].clone().into_iter().collect()
    };

    context.insert("printer".to_owned(), status);
    context.insert("rawparams".to_owned(), call.raw_params().into());
    context.insert(
        "params".to_owned(),
        serde_json::to_value(&call.params).unwrap(),
    );

    SAID.take();

    let template = COMPILED.environment.get_template(name).unwrap();
    let output = template.render(Serde(context));
    let Said { messages, refusal } = SAID.take();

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
