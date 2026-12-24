use std::collections::BTreeMap;

pub type Names = BTreeMap<String, Option<Worth>>;

const ESCAPE: char = '\\';

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Token<'a> {
    Name(&'a str),
    Text(&'a str),
    Number(&'a str),
    Equal,
    Unequal,
    Sign(char),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Worth {
    Text(String),
    Number(f64),
    Found(Found),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub is_json: bool,
    pub keys: Vec<String>,
    pub is_a_number: bool,
    pub scale: f64,
    is_changed: bool,
}

impl Default for Found {
    fn default() -> Self {
        Self {
            is_json: false,
            keys: Vec::new(),
            is_a_number: false,
            scale: 1.0,
            is_changed: false,
        }
    }
}

pub fn tokens_of(written: &str) -> Vec<Token<'_>> {
    let mut tokens = Vec::new();
    let mut rest = written.trim_start();

    while let Some(first) = rest.chars().next() {
        let (token, length) = first_token(first, rest);

        tokens.push(token);
        rest = rest[length..].trim_start();
    }

    tokens
}

fn first_token(first: char, rest: &str) -> (Token<'_>, usize) {
    let length_of =
        |belongs: fn(char) -> bool| rest.find(|sign| !belongs(sign)).unwrap_or(rest.len());

    match first {
        '"' | '\'' => {
            let text = rest[1..]
                .split_once(first)
                .map(|(text, _)| text)
                .filter(|text| !text.contains(ESCAPE));

            match text {
                Some(text) => (Token::Text(text), text.len() + 2),
                None => (Token::Sign(first), 1),
            }
        }

        _ if rest.starts_with("==") => (Token::Equal, 2),
        _ if rest.starts_with("!=") => (Token::Unequal, 2),

        _ if first.is_ascii_digit() => {
            let length = length_of(|sign| sign.is_ascii_digit() || sign == '.');

            (Token::Number(&rest[..length]), length)
        }

        _ if first.is_ascii_alphabetic() || first == '_' => {
            let length = length_of(|sign| sign.is_ascii_alphanumeric() || sign == '_');

            (Token::Name(&rest[..length]), length)
        }

        _ => (Token::Sign(first), first.len_utf8()),
    }
}

pub fn worth_of(tokens: &[Token<'_>], names: &Names) -> Option<Worth> {
    let mut reading = Reading { tokens, names };

    let worth = reading.expression()?;

    reading.tokens.is_empty().then_some(worth)
}

pub fn is_true(tokens: &[Token<'_>], names: &Names) -> Option<bool> {
    let mut reading = Reading { tokens, names };

    let truth = reading.condition()?;

    reading.tokens.is_empty().then_some(truth)
}

struct Reading<'a> {
    tokens: &'a [Token<'a>],
    names: &'a Names,
}

impl<'a> Reading<'a> {
    fn next(&mut self) -> Option<Token<'a>> {
        let (first, rest) = self.tokens.split_first()?;

        self.tokens = rest;

        Some(*first)
    }

    fn takes(&mut self, wanted: Token<'_>) -> bool {
        let is_next = self.tokens.first() == Some(&wanted);

        if is_next {
            self.tokens = &self.tokens[1..];
        }

        is_next
    }

    fn expression(&mut self) -> Option<Worth> {
        let when_true = self.joined()?;

        if !self.takes(Token::Name("if")) {
            return Some(when_true);
        }

        let is_true = self.condition()?;

        if !self.takes(Token::Name("else")) {
            return None;
        }

        let otherwise = self.expression()?;

        Some(if is_true { when_true } else { otherwise })
    }

    fn condition(&mut self) -> Option<bool> {
        let left = self.joined()?;
        let is_equality = match self.next()? {
            Token::Equal => true,
            Token::Unequal => false,
            _ => return None,
        };

        match (left, self.joined()?) {
            (Worth::Text(left), Worth::Text(right)) => Some((left == right) == is_equality),
            _ => None,
        }
    }

    fn joined(&mut self) -> Option<Worth> {
        let mut whole = self.product()?;

        while self.takes(Token::Sign('+')) || self.takes(Token::Sign('~')) {
            whole = match (whole, self.product()?) {
                (Worth::Text(before), Worth::Text(after)) => Worth::Text(before + &after),
                _ => return None,
            };
        }

        Some(whole)
    }

    fn product(&mut self) -> Option<Worth> {
        let mut whole = self.member()?;

        loop {
            if self.takes(Token::Sign('*')) {
                whole = match (whole, self.member()?) {
                    (Worth::Number(left), Worth::Number(right)) => Worth::Number(left * right),

                    (Worth::Found(found), Worth::Number(factor))
                    | (Worth::Number(factor), Worth::Found(found)) => {
                        Worth::Found(found.scaled(factor)?)
                    }

                    _ => return None,
                };
            } else if self.takes(Token::Sign('/')) {
                whole = match (whole, self.member()?) {
                    (Worth::Number(left), Worth::Number(right)) => Worth::Number(left / right),

                    (Worth::Found(found), Worth::Number(divisor)) => {
                        Worth::Found(found.scaled(divisor.recip())?)
                    }

                    _ => return None,
                };
            } else {
                return Some(whole);
            }
        }
    }

    fn member(&mut self) -> Option<Worth> {
        let mut worth = match self.next()? {
            Token::Name(name) => self.names.get(name)?.clone()?,
            Token::Text(text) => Worth::Text(text.to_owned()),
            Token::Number(number) => Worth::Number(number.parse().ok()?),

            Token::Sign('(') => {
                let inside = self.expression()?;

                self.takes(Token::Sign(')')).then_some(inside)?
            }

            _ => return None,
        };

        loop {
            worth = if self.takes(Token::Sign('[')) {
                let key = match self.next()? {
                    Token::Text(key) => key,
                    Token::Number(at) if at.parse::<usize>().is_ok() => at,
                    _ => return None,
                };

                self.takes(Token::Sign(']')).then_some(())?;
                worth.within(key)?
            } else if self.takes(Token::Sign('.')) {
                let Token::Name(name) = self.next()? else {
                    return None;
                };

                if self.takes(Token::Sign('(')) {
                    self.takes(Token::Sign(')')).then_some(())?;
                    worth.called(name)?
                } else {
                    worth.within(name)?
                }
            } else if self.takes(Token::Sign('|')) {
                let Token::Name(name) = self.next()? else {
                    return None;
                };

                worth.filtered(name)?
            } else {
                return Some(worth);
            };
        }
    }
}

impl Worth {
    fn within(self, key: &str) -> Option<Self> {
        match self {
            Self::Found(mut found) if found.is_json && !found.is_changed => {
                if key.is_empty() || key.contains('.') {
                    return None;
                }

                found.keys.push(key.to_owned());

                Some(Self::Found(found))
            }

            _ => None,
        }
    }

    fn called(self, method: &str) -> Option<Self> {
        match method {
            "upper" | "lower" | "strip" => self.filtered(method),
            _ => None,
        }
    }

    fn filtered(self, filter: &str) -> Option<Self> {
        match (self, filter) {
            (Self::Text(text), "upper") => Some(Self::Text(text.to_uppercase())),
            (Self::Text(text), "lower") => Some(Self::Text(text.to_lowercase())),
            (Self::Text(text), "trim" | "strip") => Some(Self::Text(text.trim().to_owned())),
            (Self::Text(text), "string") => Some(Self::Text(text)),

            (Self::Found(found), "fromjson") if !found.is_json && !found.is_changed => {
                Some(Self::Found(Found {
                    is_json: true,
                    ..found
                }))
            }

            (Self::Found(found), "float") => Some(Self::Found(Found {
                is_a_number: true,
                is_changed: true,
                ..found
            })),

            (Self::Found(found), "upper" | "lower" | "trim" | "strip" | "string") => {
                Some(Self::Found(Found {
                    is_changed: true,
                    ..found
                }))
            }

            _ => None,
        }
    }
}

impl Found {
    fn scaled(self, factor: f64) -> Option<Self> {
        let scale = self.scale * factor;
        let is_possible = (self.is_a_number || self.is_json) && scale.is_finite() && scale != 0.0;

        is_possible.then_some(Self {
            scale,
            is_a_number: true,
            is_changed: true,
            ..self
        })
    }
}
