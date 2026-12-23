use std::str::Chars;

use serde_json::{Map, Number, Value};

pub fn parse_literal(text: &str) -> Option<Value> {
    let mut reader = Reader { rest: text.trim() };

    let value = reader.value()?;

    reader.rest.trim().is_empty().then_some(value)
}

struct Reader<'a> {
    rest: &'a str,
}

impl Reader<'_> {
    fn value(&mut self) -> Option<Value> {
        self.rest = self.rest.trim_start();

        match self.rest.chars().next()? {
            '[' => self.items(']').map(|(items, _)| Value::Array(items)),
            '(' => self.parenthesised(),
            '{' => self.entries(),
            quote @ ('\'' | '"') => self.string(quote).map(Value::String),
            _ => self.word(),
        }
    }

    fn parenthesised(&mut self) -> Option<Value> {
        let (mut items, has_comma) = self.items(')')?;

        if items.len() == 1 && !has_comma {
            return items.pop();
        }

        Some(Value::Array(items))
    }

    fn items(&mut self, close: char) -> Option<(Vec<Value>, bool)> {
        let mut items = Vec::new();
        let mut has_comma = false;

        self.rest = &self.rest[1..];

        loop {
            if self.take(close) {
                return Some((items, has_comma));
            }

            if !items.is_empty() && !has_comma {
                return None;
            }

            items.push(self.value()?);
            has_comma = self.take(',');
        }
    }

    fn entries(&mut self) -> Option<Value> {
        let mut entries = Map::new();
        let mut expects_entry = true;

        self.rest = &self.rest[1..];

        loop {
            if self.take('}') {
                return Some(Value::Object(entries));
            }

            if !expects_entry {
                return None;
            }

            let key = match self.value()? {
                Value::String(key) => key,
                key @ (Value::Number(_) | Value::Bool(_) | Value::Null) => key.to_string(),
                Value::Array(_) | Value::Object(_) => return None,
            };

            if !self.take(':') {
                return None;
            }

            entries.insert(key, self.value()?);
            expects_entry = self.take(',');
        }
    }

    fn string(&mut self, quote: char) -> Option<String> {
        let mut text = String::new();
        let mut characters = self.rest[1..].chars();

        loop {
            match characters.next()? {
                '\\' => match characters.next()? {
                    'n' => text.push('\n'),
                    't' => text.push('\t'),
                    'x' => text.push(character_numbered(&mut characters, 2)?),
                    'u' => text.push(character_numbered(&mut characters, 4)?),
                    'U' => text.push(character_numbered(&mut characters, 8)?),
                    known @ ('\\' | '\'' | '"') => text.push(known),
                    other => text.extend(['\\', other]),
                },

                character if character == quote => {
                    self.rest = characters.as_str();
                    return Some(text);
                }

                character => text.push(character),
            }
        }
    }

    fn word(&mut self) -> Option<Value> {
        let end = self
            .rest
            .find(|character: char| character.is_whitespace() || ",:)]}".contains(character))
            .unwrap_or(self.rest.len());
        let (word, rest) = self.rest.split_at(end);

        self.rest = rest;

        match word {
            "True" => Some(Value::Bool(true)),
            "False" => Some(Value::Bool(false)),
            "None" => Some(Value::Null),
            _ => number(word),
        }
    }

    fn take(&mut self, wanted: char) -> bool {
        let trimmed = self.rest.trim_start();
        let Some(rest) = trimmed.strip_prefix(wanted) else {
            return false;
        };

        self.rest = rest;
        true
    }
}

fn character_numbered(characters: &mut Chars, digits: usize) -> Option<char> {
    let written: String = characters.take(digits).collect();
    let is_whole = written.len() == digits && written.bytes().all(|byte| byte.is_ascii_hexdigit());

    is_whole
        .then(|| u32::from_str_radix(&written, 16).ok())
        .flatten()
        .and_then(char::from_u32)
}

fn number(word: &str) -> Option<Value> {
    word.parse::<i64>()
        .map(Value::from)
        .ok()
        .or_else(|| Number::from_f64(word.parse().ok()?).map(Value::Number))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn python_literals_become_json() {
        let cases = [
            ("60", json!(60)),
            ("-0.5", json!(-0.5)),
            ("'PLA+'", json!("PLA+")),
            (r"'\x23 \u017b\U0001f600 \\ \' \q'", json!("# Ż😀 \\ ' \\q")),
            ("True", json!(true)),
            ("None", json!(null)),
            ("(1)", json!(1)),
            ("(1,)", json!([1])),
            ("[]", json!([])),
            ("[(1, 2.5), ['a'],]", json!([[1, 2.5], ["a"]])),
            (
                "{'speed': 80, 'on': False}",
                json!({"speed": 80, "on": false}),
            ),
        ];

        for (text, expected) in cases {
            assert_eq!(parse_literal(text), Some(expected), "{text}");
        }
    }

    #[test]
    fn anything_else_is_not_a_literal() {
        for text in [
            "",
            "PLA",
            "true",
            "[1 2]",
            "[1",
            "{'a'}",
            "1 2",
            "nan",
            r"'\x2'",
            r"'\u12g4'",
        ] {
            assert_eq!(parse_literal(text), None, "{text}");
        }
    }
}
