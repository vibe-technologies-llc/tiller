use std::{collections::BTreeMap, iter::Peekable, str::Chars};

use crate::refusal::Refusal;

#[derive(Clone, Debug, PartialEq)]
pub struct Command {
    name: String,
    line: String,
    parameters: BTreeMap<String, String>,
}

impl Command {
    pub fn parse(line: &str) -> Self {
        let line = line.trim();
        let code = line
            .split(';')
            .next()
            .unwrap_or_default()
            .to_ascii_uppercase();
        let (before, words) = split_words(&code);

        let is_numbered = before.is_empty() && words.first().is_some_and(|(key, _)| *key == "N");
        let (key, value) = words
            .get(usize::from(is_numbered))
            .copied()
            .unwrap_or_default();

        Self {
            name: format!("{before}{key}{value}").trim().to_owned(),
            line: line.to_owned(),
            parameters: words
                .into_iter()
                .map(|(key, value)| (key.to_owned(), value.trim().to_owned()))
                .collect(),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn line(&self) -> &str {
        &self.line
    }

    pub fn parameters(&self) -> &BTreeMap<String, String> {
        &self.parameters
    }

    pub fn is_extended(&self) -> bool {
        !self.name.as_bytes().get(1).is_some_and(u8::is_ascii_digit)
    }

    pub fn read_options(&mut self) -> Result<(), Refusal> {
        self.parameters =
            split_options(self.raw_parameters()).map_err(|Unfinished| Refusal::Malformed {
                line: self.line.clone(),
            })?;

        Ok(())
    }

    pub fn raw_parameters(&self) -> &str {
        self.raw_parameters_after(&self.name)
    }

    pub fn raw_parameters_after(&self, name: &str) -> &str {
        let line = self.line.as_str();
        let upper = line.to_ascii_uppercase();
        let start = upper.find(name).unwrap_or_default();

        let end = if start == 0 {
            line.len()
        } else {
            start_of_checksum(line).unwrap_or(line.len())
        };
        let raw = line.get(start + name.len()..end).unwrap_or_default();

        raw.strip_prefix(char::is_whitespace).unwrap_or(raw)
    }

    pub fn text(&self, name: &str) -> Option<&str> {
        self.parameters.get(name).map(String::as_str)
    }

    pub fn required(&self, name: &'static str) -> Result<&str, Refusal> {
        self.text(name).ok_or_else(|| Refusal::MissingParameter {
            line: self.line.clone(),
            name,
        })
    }

    pub fn number(&self, name: &'static str) -> Result<Option<f64>, Refusal> {
        self.text(name)
            .map(|value| {
                value
                    .parse()
                    .ok()
                    .filter(|number: &f64| number.is_finite())
                    .ok_or_else(|| self.unparsable(value))
            })
            .transpose()
    }

    pub fn number_from(&self, name: &'static str, lowest: f64) -> Result<Option<f64>, Refusal> {
        let number = self.number(name)?;

        if number.is_some_and(|number| number < lowest) {
            return Err(Refusal::BelowMinimum {
                line: self.line.clone(),
                name,
                limit: format!("{lowest:?}"),
            });
        }

        Ok(number)
    }

    pub fn number_within(
        &self,
        name: &'static str,
        lowest: f64,
        highest: f64,
    ) -> Result<Option<f64>, Refusal> {
        let number = self.number_from(name, lowest)?;

        if number.is_some_and(|number| number > highest) {
            return Err(Refusal::AboveMaximum {
                line: self.line.clone(),
                name,
                limit: format!("{highest:?}"),
            });
        }

        Ok(number)
    }

    pub fn number_above(&self, name: &'static str, floor: f64) -> Result<Option<f64>, Refusal> {
        let number = self.number(name)?;

        if number.is_some_and(|number| number <= floor) {
            return Err(Refusal::NotAbove {
                line: self.line.clone(),
                name,
                limit: format!("{floor:?}"),
            });
        }

        Ok(number)
    }

    pub fn number_below(
        &self,
        name: &'static str,
        lowest: f64,
        ceiling: f64,
    ) -> Result<Option<f64>, Refusal> {
        let number = self.number_from(name, lowest)?;

        if number.is_some_and(|number| number >= ceiling) {
            return Err(Refusal::NotBelow {
                line: self.line.clone(),
                name,
                limit: format!("{ceiling:?}"),
            });
        }

        Ok(number)
    }

    pub fn whole_from(&self, name: &'static str, lowest: i64) -> Result<Option<i64>, Refusal> {
        let number = self.whole(name)?;

        if number.is_some_and(|number| number < lowest) {
            return Err(Refusal::BelowMinimum {
                line: self.line.clone(),
                name,
                limit: lowest.to_string(),
            });
        }

        Ok(number)
    }

    pub fn whole_within(
        &self,
        name: &'static str,
        lowest: i64,
        highest: i64,
    ) -> Result<Option<i64>, Refusal> {
        let number = self.whole(name)?;

        if number.is_some_and(|number| number < lowest) {
            return Err(Refusal::BelowMinimum {
                line: self.line.clone(),
                name,
                limit: lowest.to_string(),
            });
        }

        if number.is_some_and(|number| number > highest) {
            return Err(Refusal::AboveMaximum {
                line: self.line.clone(),
                name,
                limit: highest.to_string(),
            });
        }

        Ok(number)
    }

    pub fn whole(&self, name: &'static str) -> Result<Option<i64>, Refusal> {
        self.text(name)
            .map(|value| value.parse().map_err(|_| self.unparsable(value)))
            .transpose()
    }

    pub fn count(&self, name: &'static str) -> Result<Option<u32>, Refusal> {
        self.whole(name)?
            .map(|number| {
                if number < 0 {
                    return Err(Refusal::BelowMinimum {
                        line: self.line.clone(),
                        name,
                        limit: "0".to_owned(),
                    });
                }

                u32::try_from(number).map_err(|_| self.unparsable(&number.to_string()))
            })
            .transpose()
    }

    pub fn choice<'a>(&self, key: &'static str, choices: &[&'a str]) -> Result<&'a str, Refusal> {
        let value = self.required(key)?;

        if let Some(choice) = choices.iter().find(|choice| **choice == value) {
            return Ok(choice);
        }

        let near = choices
            .iter()
            .rfind(|choice| !value.is_empty() && choice.contains(value));
        let hint = near.map_or_else(
            || {
                let quoted: Vec<String> =
                    choices.iter().map(|choice| format!("'{choice}'")).collect();

                format!(". Options: {}", quoted.join(", "))
            },
            |choice| format!(". Did you mean '{choice}'?"),
        );

        Err(Refusal::NotAChoice {
            value: value.to_owned(),
            key,
            hint,
        })
    }

    fn unparsable(&self, value: &str) -> Refusal {
        Refusal::Unparsable {
            line: self.line.clone(),
            value: value.to_owned(),
        }
    }
}

fn split_words(code: &str) -> (&str, Vec<(&str, &str)>) {
    let is_letter = |character: char| character.is_ascii_uppercase() || character == '_';
    let starts_key = |character: char| is_letter(character) || character == '*';
    let (before, mut rest) = code.split_at(code.find(starts_key).unwrap_or(code.len()));
    let mut words = Vec::new();

    while !rest.is_empty() {
        let key_end = if rest.starts_with('*') {
            1
        } else {
            rest.find(|character| !is_letter(character))
                .unwrap_or(rest.len())
        };
        let (key, after) = rest.split_at(key_end);
        let (value, next) = after.split_at(after.find(starts_key).unwrap_or(after.len()));

        words.push((key, value));
        rest = next;
    }

    (before, words)
}

struct Unfinished;

fn split_options(raw: &str) -> Result<BTreeMap<String, String>, Unfinished> {
    let mut characters = raw.chars().peekable();
    let mut options = BTreeMap::new();

    while let Some(token) = next_token(&mut characters)? {
        let (key, value) = token.split_once('=').ok_or(Unfinished)?;

        options.insert(key.to_ascii_uppercase(), value.to_owned());
    }

    Ok(options)
}

fn next_token(characters: &mut Peekable<Chars>) -> Result<Option<String>, Unfinished> {
    while characters.next_if(|next| next.is_whitespace()).is_some() {}

    let mut token = String::new();
    let mut has_started = false;

    while let Some(character) = characters.next() {
        match character {
            '#' | ';' => {
                characters.by_ref().for_each(drop);
                break;
            }

            '\'' | '"' => read_quoted(characters, character, &mut token)?,
            '\\' => token.push(characters.next().ok_or(Unfinished)?),
            _ if character.is_whitespace() => break,
            _ => token.push(character),
        }

        has_started = true;
    }

    Ok(has_started.then_some(token))
}

fn read_quoted(
    characters: &mut Peekable<Chars>,
    quote: char,
    token: &mut String,
) -> Result<(), Unfinished> {
    loop {
        match characters.next().ok_or(Unfinished)? {
            character if character == quote => return Ok(()),

            '\\' if quote == '"' => {
                let escaped = characters.next().ok_or(Unfinished)?;

                if escaped != '\\' && escaped != '"' {
                    token.push('\\');
                }

                token.push(escaped);
            }

            character => token.push(character),
        }
    }
}

fn start_of_checksum(line: &str) -> Option<usize> {
    let star = line.rfind('*')?;
    let digits = &line[star + 1..];

    (!digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())).then_some(star)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn extended(line: &str) -> Command {
        let mut command = Command::parse(line);

        command.read_options().unwrap();
        command
    }

    #[test]
    fn a_move_is_read_however_it_is_spaced() {
        for line in [
            "G1 X10.5 Y-3 F1200",
            "g1x10.5y-3f1200 ; walls",
            "N7 G1 X10.5 Y-3 F1200*52",
        ] {
            let command = Command::parse(line);

            assert_eq!(command.name(), "G1", "{line}");
            assert_eq!(command.number("X"), Ok(Some(10.5)), "{line}");
            assert_eq!(command.number("Y"), Ok(Some(-3.0)), "{line}");
            assert_eq!(command.number("F"), Ok(Some(1200.0)), "{line}");
        }
    }

    #[test]
    fn options_keep_their_case_and_may_be_quoted() {
        let command = extended(r#"SDCARD_PRINT_FILE filename="Parts/My \"big\" box.gcode" # now"#);

        assert_eq!(command.name(), "SDCARD_PRINT_FILE");
        assert_eq!(
            command.text("FILENAME"),
            Some(r#"Parts/My "big" box.gcode"#)
        );
    }

    #[test]
    fn an_option_without_a_value_is_malformed() {
        for line in ["SET_PIN PIN", "SET_PIN PIN='caselight"] {
            let mut command = Command::parse(line);

            assert_eq!(
                command.read_options(),
                Err(Refusal::Malformed {
                    line: line.to_owned()
                })
            );
        }
    }

    #[test]
    fn raw_parameters_are_the_text_as_typed() {
        let command = Command::parse("M117 Layer 3 of 9");

        assert_eq!(command.raw_parameters_after("M117"), "Layer 3 of 9");
    }

    #[test]
    fn a_wrong_choice_is_told_what_there_is() {
        let choices = ["extruder", "heater_bed"];

        let near = extended("SET_HEATER_TEMPERATURE HEATER=bed").choice("HEATER", &choices);
        let far = extended("SET_HEATER_TEMPERATURE HEATER=oven").choice("HEATER", &choices);

        assert_eq!(
            near.unwrap_err().to_string(),
            "The value 'bed' is not valid for HEATER. Did you mean 'heater_bed'?"
        );
        assert_eq!(
            far.unwrap_err().to_string(),
            "The value 'oven' is not valid for HEATER. Options: 'extruder', 'heater_bed'"
        );
    }
}
