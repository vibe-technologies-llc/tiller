use super::units;

const BETWEEN_PHRASES: char = '|';
const NEEDS_ONE_OF_ITS_OPTIONS: char = '+';

pub struct Value {
    pub written: String,
    pub in_words: String,
}

pub trait Values {
    fn given(&self, name: &str) -> Option<Value>;
    fn otherwise(&self, name: &str) -> Option<Value>;
}

pub fn choose(phrases: &str, values: &impl Values) -> Option<String> {
    if phrases.is_empty() {
        return None;
    }

    let mut fitting = phrases
        .split(BETWEEN_PHRASES)
        .map(|phrase| after_its_condition(phrase, values));

    let fitting: Vec<_> = fitting.by_ref().flatten().collect();

    let with_what_is_given = |name: &str| values.given(name);
    let with_defaults = |name: &str| values.given(name).or_else(|| values.otherwise(name));

    fitting
        .iter()
        .find_map(|phrase| fill(phrase, values, &with_what_is_given))
        .or_else(|| {
            fitting
                .iter()
                .find_map(|phrase| fill(phrase, values, &with_defaults))
        })
}

fn after_its_condition<'p>(phrase: &'p str, values: &impl Values) -> Option<&'p str> {
    let Some((condition, rest)) = phrase.split_once('?') else {
        return Some(phrase);
    };

    let Some((name, wanted)) = condition.split_once('=') else {
        return values.given(condition).map(|_| rest);
    };

    let value = values.given(name).or_else(|| values.otherwise(name))?;

    let is_as_wanted = match (units::number(&value.written), units::number(wanted)) {
        (Some(value), Some(wanted)) => (value - wanted).abs() < f64::EPSILON,
        _ => value.written.eq_ignore_ascii_case(wanted),
    };

    is_as_wanted.then_some(rest)
}

fn fill(
    phrase: &str,
    values: &impl Values,
    needed: &impl Fn(&str) -> Option<Value>,
) -> Option<String> {
    let given = |name: &str| values.given(name);

    let bare = phrase.strip_prefix(NEEDS_ONE_OF_ITS_OPTIONS);
    let mut rest = bare.unwrap_or(phrase);
    let mut filled = String::new();
    let mut has_an_option = false;

    while let Some((before, after)) = rest.split_once('[') {
        let (option, behind) = after.split_once(']')?;

        filled.push_str(&with_values(before, needed)?);

        if let Some(option) = with_values(option, &given) {
            filled.push_str(&option);
            has_an_option = true;
        }

        rest = behind;
    }

    filled.push_str(&with_values(rest, needed)?);

    (has_an_option || bare.is_none()).then(|| filled.trim_end_matches(',').to_owned())
}

fn with_values(text: &str, value_of: &impl Fn(&str) -> Option<Value>) -> Option<String> {
    let mut filled = String::new();
    let mut rest = text;

    while let Some((before, after)) = rest.split_once('{') {
        let (name, behind) = after.split_once('}')?;

        filled.push_str(before);
        filled.push_str(&value_of(name)?.in_words);
        rest = behind;
    }

    filled.push_str(rest);

    Some(filled)
}
