mod pretend;

use std::sync::{Arc, OnceLock};

use minijinja::{
    Environment, Error, ErrorKind, UndefinedBehavior,
    syntax::SyntaxConfig,
    value::{Kwargs, Serde, Value as Shown},
};
use serde_json::Value;

use super::macros::{RenderedLine, Rendering};
use crate::language::{LineState, syntax};

const MOST_STEPS: u64 = 2_000_000;
const DEEPEST: usize = 64;

const NUMBER_BEGINS: char = '\u{f0000}';
const NUMBER_ENDS: char = '\u{f0001}';

const MACRO: &str = "gcode_macro ";
const VARIABLE: &str = "variable_";

#[must_use]
pub fn render_macro(name: &str, gcode: &str, settings: &Value) -> Rendering {
    let refusal = Arc::new(OnceLock::new());
    let environment = environment(&refusal);

    let written = with_line_numbers(gcode);

    let template = match environment.template_from_str(&written) {
        Ok(template) => template,

        Err(error) => {
            return Rendering::NotUnderstood {
                line: error.line().and_then(|line| u64::try_from(line).ok()),
                reason: words_of(&error),
            };
        }
    };

    let named = [
        (
            "printer",
            pretend::printer(settings, |text| literal(&environment, text)),
        ),
        ("params", Shown::from_pairs::<_, String, String>([])),
        ("rawparams", Shown::from("")),
    ];

    let context = Shown::from_pairs(
        variables(name, settings, &environment)
            .into_iter()
            .chain(named.map(|(name, value)| (name.to_owned(), value))),
    );

    match template.render(context) {
        Ok(text) => Rendering::Done(numbered_lines(&text)),

        Err(error) => refusal.get().map_or_else(
            || Rendering::Failed {
                reason: words_of(&error),
            },
            |said: &String| Rendering::Refused { said: said.clone() },
        ),
    }
}

fn environment(refusal: &Arc<OnceLock<String>>) -> Environment<'static> {
    let mut environment = Environment::new();

    if let Ok(klippers) = SyntaxConfig::builder()
        .block_delimiters("{%", "%}")
        .variable_delimiters("{", "}")
        .build()
    {
        environment.set_syntax(klippers);
    }

    environment.set_fuel(Some(MOST_STEPS));
    environment.set_recursion_limit(DEEPEST);
    environment.set_undefined_behavior(UndefinedBehavior::SemiStrict);
    environment.set_unknown_method_callback(minijinja_contrib::pycompat::unknown_method_callback);

    environment.add_function("action_respond_info", |_: Shown| "");
    environment.add_function("action_emergency_stop", |_: Option<Shown>| "");
    environment.add_function("action_call_remote_method", |_: Shown, _: Kwargs| "");

    environment.add_function("action_raise_error", {
        let refusal = Arc::clone(refusal);

        move |said: String| {
            refusal.get_or_init(|| said);
            Err::<String, _>(Error::new(ErrorKind::InvalidOperation, "refused"))
        }
    });

    environment
}

fn words_of(error: &Error) -> String {
    let what = error.kind().to_string();

    match error.detail() {
        Some(detail) => format!("{what}: {detail}"),
        None => what,
    }
}

fn literal(environment: &Environment<'_>, written: &str) -> Option<Shown> {
    environment
        .compile_expression(written)
        .ok()?
        .eval(())
        .ok()
        .filter(|value| !value.is_undefined())
}

fn variables(name: &str, settings: &Value, environment: &Environment<'_>) -> Vec<(String, Shown)> {
    settings
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(section, _)| {
            section
                .strip_prefix(MACRO)
                .is_some_and(|section| section.trim().eq_ignore_ascii_case(name))
        })
        .flat_map(|(_, options)| variables_of(options, |text| literal(environment, text)))
        .collect()
}

fn variables_of(options: &Value, literal: impl Fn(&str) -> Option<Shown>) -> Vec<(String, Shown)> {
    options
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(option, value)| {
            let variable = option.strip_prefix(VARIABLE)?;

            let value = match value {
                Value::String(written) => literal(written)?,
                value => Shown::from(Serde(value)),
            };

            Some((variable.to_owned(), value))
        })
        .collect()
}

fn with_line_numbers(gcode: &str) -> String {
    let mut numbered = String::with_capacity(gcode.len() * 2);
    let mut state = LineState::MACRO;
    let mut swallows_the_break = false;

    for (number, line) in (1_u64..).zip(gcode.lines()) {
        let end = syntax::end_of_configuration(line.as_bytes());
        let written = line.get(..end).unwrap_or(line);
        let text = written.trim();

        let is_joined = swallows_the_break || text.starts_with("{%-") || text.starts_with("{-");

        if number > 1 {
            numbered.push('\n');
        }

        if state == LineState::MACRO && !is_joined {
            numbered.extend([NUMBER_BEGINS]);
            numbered.push_str(&number.to_string());
            numbered.extend([NUMBER_ENDS]);
        }

        numbered.push_str(written);
        state = state.after(line.as_bytes());
        swallows_the_break = text.ends_with("-%}")
            || text.ends_with("-}")
            || (swallows_the_break && text.is_empty());
    }

    numbered
}

fn numbered_lines(rendered: &str) -> Vec<RenderedLine> {
    let mut written_in_line = 1;

    rendered
        .lines()
        .filter_map(|line| {
            let mut text = String::with_capacity(line.len());
            let mut rest = line;

            while let Some((before, after)) = rest.split_once(NUMBER_BEGINS) {
                let (number, after) = after.split_once(NUMBER_ENDS).unwrap_or((after, ""));

                text.push_str(before);
                written_in_line = number.parse().unwrap_or(written_in_line);
                rest = after;
            }

            text.push_str(rest);

            (!text.trim().is_empty()).then_some(RenderedLine {
                text,
                written_in_line,
            })
        })
        .collect()
}
