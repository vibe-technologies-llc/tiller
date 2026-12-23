use super::Reason;

const SAVED_STATE: &str = "tiller_move";

#[derive(Debug)]
pub struct Script {
    words: Vec<String>,
}

impl Script {
    pub fn command(command: &str) -> Self {
        Self {
            words: vec![command.to_owned()],
        }
    }

    pub fn name(self, key: &str, value: &str) -> Result<Self, Reason> {
        Ok(self.word(format!("{key}={}", quoted(value)?)))
    }

    pub fn number(self, key: &str, value: f64) -> Result<Self, Reason> {
        Ok(self.word(format!("{key}={}", number(value)?)))
    }

    pub fn letter(self, letter: char, value: f64) -> Result<Self, Reason> {
        Ok(self.word(format!("{letter}{}", number(value)?)))
    }

    pub fn whole(self, key: &str, value: usize) -> Self {
        self.word(format!("{key}={value}"))
    }

    pub fn after(self, mode: &str) -> String {
        format!(
            "SAVE_GCODE_STATE NAME={SAVED_STATE}\n{mode}\n{}\n{}",
            self.finish(),
            put_back()
        )
    }

    pub fn finish(self) -> String {
        self.words.join(" ")
    }

    fn word(mut self, word: String) -> Self {
        self.words.push(word);
        self
    }
}

pub fn put_back() -> String {
    format!("RESTORE_GCODE_STATE NAME={SAVED_STATE}")
}

pub fn is_a_move_of_ours(script: &str) -> bool {
    script.lines().any(|line| line == put_back())
}

pub fn macro_call<'a>(
    name: &str,
    arguments: impl Iterator<Item = (&'a str, &'a str)>,
) -> Result<String, Reason> {
    if !is_command_name(name) {
        return Err(Reason::UnfitText(name.to_owned()));
    }

    let mut script = Script::command(&name.to_uppercase());

    for (key, value) in arguments.filter(|(_, value)| !value.trim().is_empty()) {
        if !is_parameter_name(key) {
            return Err(Reason::UnfitText(key.to_owned()));
        }

        script = if is_traditional(name) {
            script.word(format!("{key}{}", bare(value)?))
        } else {
            script.name(key, value)?
        };
    }

    Ok(script.finish())
}

pub fn checked_file(file: &str) -> Result<String, Reason> {
    if file.trim().is_empty() || file.chars().any(char::is_control) {
        return Err(Reason::UnfitText(file.to_owned()));
    }

    Ok(file.to_owned())
}

fn number(value: f64) -> Result<String, Reason> {
    if !value.is_finite() {
        return Err(Reason::NotANumber);
    }

    let digits = format!("{value:.4}");
    let short = digits.trim_end_matches('0').trim_end_matches('.');

    Ok(if short == "-0" { "0" } else { short }.to_owned())
}

fn quoted(value: &str) -> Result<String, Reason> {
    let is_safe = !value.is_empty()
        && !value.contains(['"', '\'', '\\', ';'])
        && !value.chars().any(char::is_control);
    let needs_no_quotes = value
        .chars()
        .all(|character| character.is_alphanumeric() || matches!(character, '_' | '-' | '.'));

    if !is_safe {
        Err(Reason::UnfitText(value.to_owned()))
    } else if needs_no_quotes {
        Ok(value.to_owned())
    } else {
        Ok(format!("\"{value}\""))
    }
}

fn bare(value: &str) -> Result<&str, Reason> {
    let value = value.trim();
    let is_number = value
        .chars()
        .all(|character| character.is_ascii_digit() || matches!(character, '-' | '.'));

    if is_number {
        Ok(value)
    } else {
        Err(Reason::UnfitText(value.to_owned()))
    }
}

fn is_command_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '_' | '.'))
}

fn is_parameter_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_')
}

fn is_traditional(name: &str) -> bool {
    let mut characters = name.chars();

    characters
        .next()
        .is_some_and(|letter| letter.is_ascii_alphabetic())
        && !characters.as_str().is_empty()
        && characters.all(|character| character.is_ascii_digit() || character == '.')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_short_and_finite() {
        let written = [
            (215.0, "215"),
            (0.05, "0.05"),
            (-0.000_01, "0"),
            (-12.345_67, "-12.3457"),
            (100.0, "100"),
        ];

        for (value, text) in written {
            assert_eq!(number(value).unwrap(), text);
        }

        for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(number(value), Err(Reason::NotANumber));
        }
    }

    #[test]
    fn text_that_could_end_the_line_or_the_quotes_is_refused() {
        for text in ["", "a\nM112", "a\rb", "a\"b", "a'b", "a;b", "a\\"] {
            assert!(quoted(text).is_err(), "{text:?}");
        }

        assert_eq!(quoted("chamber").unwrap(), "chamber");
        assert_eq!(quoted("PART_(1)").unwrap(), "\"PART_(1)\"");
    }

    #[test]
    fn a_macro_is_called_the_way_its_name_is_parsed() {
        let named = macro_call(
            "Load_Filament",
            [("TEMP", "215"), ("NAME", "red pla"), ("SPEED", " ")].into_iter(),
        );
        let traditional = macro_call("M600", [("X", "10"), ("Y", "-2.5")].into_iter());
        let smuggled = macro_call("M600", [("X", "10 Y20")].into_iter());

        assert_eq!(named.unwrap(), "LOAD_FILAMENT TEMP=215 NAME=\"red pla\"");
        assert_eq!(traditional.unwrap(), "M600 X10 Y-2.5");
        assert!(smuggled.is_err());
        assert!(macro_call("A\nM112", std::iter::empty()).is_err());
    }
}
