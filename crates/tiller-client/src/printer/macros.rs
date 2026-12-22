use tiller_protocol::{StatusTree, objects::MacroSettings};

use super::names;

const GCODE_MACRO: &str = "gcode_macro";
const DESCRIPTION_KLIPPER_FILLS_IN: &str = "G-Code macro";
const PARAMETERS: &str = "params";
const DEFAULT_FILTER: &str = "default";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Macro {
    pub object: String,
    pub name: String,
    pub description: Option<String>,
    pub parameters: Vec<MacroParameter>,
    pub is_hidden: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MacroParameter {
    pub name: String,
    pub default: Option<String>,
}

impl Macro {
    pub(super) fn is_one(object: &str) -> bool {
        names::kind(object) == GCODE_MACRO && names::given_name(object).is_some()
    }

    pub(super) fn read(status: &StatusTree, object: &str) -> Option<Self> {
        let name = names::given_name(object)?;
        let settings: MacroSettings = status.setting(object).unwrap_or_default();

        Some(Self {
            object: object.to_owned(),
            name: name.to_owned(),
            description: settings
                .description
                .filter(|text| !text.is_empty() && text != DESCRIPTION_KLIPPER_FILLS_IN),
            parameters: parameters(&settings.gcode),
            is_hidden: name.starts_with('_') || settings.rename_existing.is_some(),
        })
    }
}

fn parameters(template: &str) -> Vec<MacroParameter> {
    let mut found: Vec<MacroParameter> = Vec::new();

    for (start, _) in template.match_indices(PARAMETERS) {
        let is_whole_word =
            !template[..start].ends_with(|before: char| is_part_of_a_name(before) || before == '.');
        let Some((name, rest)) = accessed(&template[start + PARAMETERS.len()..]) else {
            continue;
        };

        if !is_whole_word || name.is_empty() {
            continue;
        }

        let name = name.to_uppercase();
        let default = default_in(rest);

        match found.iter_mut().find(|parameter| parameter.name == name) {
            Some(known) => known.default = known.default.take().or(default),
            None => found.push(MacroParameter { name, default }),
        }
    }

    found
}

fn accessed(after: &str) -> Option<(&str, &str)> {
    if let Some(named) = after.strip_prefix('.') {
        return Some(named.split_at(name_length(named)));
    }

    let indexed = after.strip_prefix('[')?.trim_start();
    let quote = indexed.chars().next().filter(|mark| is_quote(*mark))?;

    let (name, rest) = indexed[1..].split_once(quote)?;

    Some((name, rest.trim_start().strip_prefix(']')?))
        .filter(|(name, _)| name_length(name) == name.len())
}

fn default_in(after: &str) -> Option<String> {
    let filter = after
        .trim_start()
        .strip_prefix('|')?
        .trim_start()
        .strip_prefix(DEFAULT_FILTER)?
        .trim_start()
        .strip_prefix('(')?
        .trim_start();

    let literal = match filter.chars().next().filter(|mark| is_quote(*mark)) {
        Some(quote) => filter[1..].split_once(quote)?.0,
        None => filter.split([')', ',']).next()?.trim(),
    };
    let is_worth_showing = !literal.is_empty() && !literal.contains(['(', '[', '{']);

    is_worth_showing.then(|| literal.to_owned())
}

fn name_length(text: &str) -> usize {
    text.find(|character| !is_part_of_a_name(character))
        .unwrap_or(text.len())
}

fn is_part_of_a_name(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_'
}

fn is_quote(character: char) -> bool {
    matches!(character, '"' | '\'')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(template: &str) -> Vec<(String, Option<String>)> {
        parameters(template)
            .into_iter()
            .map(|parameter| (parameter.name, parameter.default))
            .collect()
    }

    fn parameter(name: &str, default: Option<&str>) -> (String, Option<String>) {
        (name.to_owned(), default.map(str::to_owned))
    }

    #[test]
    fn parameters_are_read_out_of_the_template_with_their_defaults() {
        let template = "
            {% set bed = params.BED|default(60)|float %}
            {% set tool = params['EXTRUDER'] | default('215') | int %}
            {% if params.name is defined %}
            M117 {params.NAME|default(\"benchy, twice\")}
            {% endif %}
            {% set z = params.Z|default(printer.toolhead.position.z) %}
            {% set w = params[\"WIPE\"]|default((1, 2)) %}
        ";

        assert_eq!(
            read(template),
            [
                parameter("BED", Some("60")),
                parameter("EXTRUDER", Some("215")),
                parameter("NAME", Some("benchy, twice")),
                parameter("Z", Some("printer.toolhead.position.z")),
                parameter("WIPE", None),
            ]
        );
    }

    #[test]
    fn what_only_looks_like_a_parameter_is_passed_over() {
        let template =
            "{rawparams} {printer.params.X} {params} {params[key]} {my_params.Y} params.";

        assert_eq!(read(template), []);
    }
}
