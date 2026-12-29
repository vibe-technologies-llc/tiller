use std::{cell::RefCell, collections::BTreeMap, sync::LazyLock};

use minijinja::{
    Environment, Error, ErrorKind,
    syntax::SyntaxConfig,
    value::{Kwargs, Serde},
};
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
    pub called: Vec<(String, Value)>,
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

struct Compiled {
    environment: Environment<'static>,
    variables: BTreeMap<String, BTreeMap<String, Value>>,
}

static SECTIONS: LazyLock<Vec<MacroSection>> = LazyLock::new(|| {
    [
        tiller_macros::PURGE,
        tiller_macros::TIMELAPSE,
        tiller_macros::PAUSE,
    ]
    .into_iter()
    .flat_map(MacroSection::read_all)
    .collect()
});

static COMPILED: LazyLock<Compiled> = LazyLock::new(|| {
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

    environment.add_function(
        "action_call_remote_method",
        |method: String, arguments: Kwargs| {
            let arguments = arguments
                .args()
                .map(|name| Ok((name.to_owned(), arguments.get::<minijinja::Value>(name)?)))
                .collect::<Result<BTreeMap<_, _>, Error>>()?;

            SAID.with_borrow_mut(|said| {
                said.called
                    .push((method, serde_json::to_value(arguments).unwrap()));
            });
            Ok("")
        },
    );

    for section in SECTIONS.iter() {
        environment
            .add_template(&section.name, section.gcode())
            .unwrap();
    }

    Compiled {
        environment,
        variables: SECTIONS
            .iter()
            .map(|section| (section.name.clone(), section.variables()))
            .collect(),
    }
});

#[derive(Default)]
struct Said {
    messages: Vec<String>,
    refusal: Option<String>,
    called: Vec<(String, Value)>,
}

thread_local! {
    static SAID: RefCell<Said> = RefCell::default();
}

pub fn keeper_of_the_variables(name: &str) -> &'static str {
    match name {
        "PAUSE" | "RESUME" | "CANCEL_PRINT" => "_TILLER_STEP_ASIDE",
        "_TILLER_TOUCH_WAIT" | "_TILLER_TOUCH_FINISH" => "_TILLER_TOUCH_WAIT",
        _ if name.starts_with("_TILLER_") => "_TILLER_STEP_ASIDE",
        _ if name.starts_with("TILLER_") => "TILLER_PURGE",
        _ => "TIMELAPSE_TAKE_FRAME",
    }
}

pub fn is_a_macro(name: &str) -> bool {
    COMPILED.variables.contains_key(name)
}

pub fn render_macro(name: &str, printer: &Printer, call: &Call) -> Rendered {
    let keeper = keeper_of_the_variables(name);
    let mut variables = COMPILED.variables[keeper].clone();

    variables.extend(call.variables.clone());

    let mut status = printer.status();

    status[format!("gcode_macro {keeper}")] = json!(variables);

    let mut context: Map<String, Value> = if name == keeper {
        variables.into_iter().collect()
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
    let Said {
        messages,
        refusal,
        called,
    } = SAID.take();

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
        called,
    }
}
