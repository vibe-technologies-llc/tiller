use std::mem;

use super::{
    Measurement, Reading,
    expression::{Found, Names, Token, Worth, is_true, tokens_of, worth_of},
    pieces::{Piece, pieces_of},
};

const DISCARDS_THE_FIRST_ANSWER: &str =
    r#"response_count == 1 and last_request.startswith("power_")"#;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    Text,
    Measurements,
}

pub struct Rendering {
    asked: Asked,
    names: Names,
    branches: Vec<Branch>,
    text: String,
    found: Vec<Found>,
    measurements: Vec<Measurement>,
}

struct Branch {
    is_followed: bool,
    is_decided: bool,
}

impl Rendering {
    pub fn of<const COUNT: usize>(
        template: &str,
        names: [(&str, Worth); COUNT],
        asked: Asked,
    ) -> Option<Self> {
        let mut rendering = Self {
            asked,
            names: names
                .into_iter()
                .map(|(name, worth)| (name.to_owned(), Some(worth)))
                .collect(),
            branches: Vec::new(),
            text: String::new(),
            found: Vec::new(),
            measurements: Vec::new(),
        };

        for piece in pieces_of(template)? {
            match piece {
                Piece::Statement(statement) => rendering.obey(statement)?,
                _ if !rendering.is_followed() => {}
                Piece::Text(text) => rendering.text.push_str(text),
                Piece::Expression(expression) => rendering.show(&tokens_of(expression))?,
            }
        }

        rendering.branches.is_empty().then_some(rendering)
    }

    pub fn text(self) -> Option<String> {
        self.found.is_empty().then(|| self.text.trim().to_owned())
    }

    pub fn found(mut self) -> Option<Found> {
        let found = self.found.pop()?;

        (self.found.is_empty() && self.text.trim().is_empty()).then_some(found)
    }

    pub fn measurements(self) -> Option<Vec<Measurement>> {
        (!self.measurements.is_empty()).then_some(self.measurements)
    }

    fn is_followed(&self) -> bool {
        self.branches.iter().all(|branch| branch.is_followed)
    }

    fn obey(&mut self, statement: &str) -> Option<()> {
        let tokens = tokens_of(statement);

        match tokens.as_slice() {
            [Token::Name("if"), ..] => {
                let holds = !self.is_followed() || self.holds(statement, &tokens[1..])?;

                self.branches.push(Branch {
                    is_followed: holds,
                    is_decided: holds,
                });
            }

            [Token::Name("elif"), condition @ ..] => {
                let mut branch = self.branches.pop()?;

                let is_in_question = !branch.is_decided && self.is_followed();

                branch.is_followed = is_in_question && is_true(condition, &self.names)?;
                branch.is_decided |= branch.is_followed;
                self.branches.push(branch);
            }

            [Token::Name("else")] => {
                let branch = self.branches.last_mut()?;

                branch.is_followed = !mem::replace(&mut branch.is_decided, true);
            }

            [Token::Name("endif")] => {
                self.branches.pop()?;
            }

            _ if !self.is_followed() => {}

            [
                Token::Name("set"),
                Token::Name(name),
                Token::Sign('='),
                worth @ ..,
            ] => {
                let worth = worth_of(worth, &self.names);

                self.names.insert((*name).to_owned(), worth);
            }

            [Token::Name("do"), expression @ ..] if self.asked == Asked::Measurements => {
                self.show(expression)?;
            }

            _ => return None,
        }

        Some(())
    }

    fn holds(&self, statement: &str, condition: &[Token<'_>]) -> Option<bool> {
        let written = statement.split_whitespace().skip(1);

        if written.eq(DISCARDS_THE_FIRST_ANSWER.split_whitespace()) {
            return Some(false);
        }

        is_true(condition, &self.names)
    }

    fn show(&mut self, expression: &[Token<'_>]) -> Option<()> {
        match (self.asked, expression) {
            (
                Asked::Measurements,
                [
                    Token::Name("set_result"),
                    Token::Sign('('),
                    Token::Text(parameter),
                    Token::Sign(','),
                    worth @ ..,
                    Token::Sign(')'),
                ],
            ) => {
                let reading = match worth_of(worth, &self.names) {
                    Some(Worth::Found(found)) => Some(Reading::from(found)),
                    _ => None,
                };

                self.measurements
                    .retain(|measurement| measurement.parameter != *parameter);
                self.measurements.push(Measurement {
                    parameter: (*parameter).to_owned(),
                    reading,
                });
            }

            (Asked::Text, _) => match worth_of(expression, &self.names)? {
                Worth::Text(text) => self.text.push_str(&text),
                Worth::Found(found) => self.found.push(found),
                Worth::Number(_) => return None,
            },

            (Asked::Measurements, _) => return None,
        }

        Some(())
    }
}
