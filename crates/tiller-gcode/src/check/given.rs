use std::{borrow::Cow, ops::Range};

use crate::language::{
    syntax::{self, Form, Line, Statement, Word},
    units,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Amount {
    Absent,
    Unknown,
    Is(f64),
}

impl Amount {
    pub fn known(self) -> Option<f64> {
        match self {
            Self::Is(number) => Some(number),
            Self::Absent | Self::Unknown => None,
        }
    }

    pub fn or(self, absent: f64) -> Self {
        match self {
            Self::Absent => Self::Is(absent),
            given => given,
        }
    }
}

#[derive(Debug)]
pub struct Given<'a> {
    pub line: &'a [u8],
    pub read: &'a Line,
    pub statement: &'a Statement,
    pub name: Cow<'a, str>,
}

impl<'a> Given<'a> {
    pub fn of(line: &'a [u8], read: &'a Line, statement: &'a Statement) -> Self {
        let written = String::from_utf8_lossy(&line[statement.name.clone()]);

        let name = if written.bytes().any(|byte| byte.is_ascii_lowercase()) {
            Cow::Owned(written.to_ascii_uppercase())
        } else {
            written
        };

        Self {
            line,
            read,
            statement,
            name,
        }
    }

    pub fn form(&self) -> Form {
        self.statement.form
    }

    pub fn word(&self, name: &str) -> Option<&'a Word> {
        self.statement
            .words
            .iter()
            .rfind(|word| self.line[word.name.clone()].eq_ignore_ascii_case(name.as_bytes()))
    }

    pub fn text(&self, name: &str) -> Option<Cow<'a, str>> {
        self.word(name)
            .filter(|word| !self.is_templated(&word.value))
            .map(|word| self.value_of(word))
    }

    pub fn value_of(&self, word: &Word) -> Cow<'a, str> {
        syntax::unquoted(&self.line[word.value.clone()])
    }

    pub fn number(&self, name: &str) -> Amount {
        match self.word(name) {
            None => Amount::Absent,
            Some(word) => self.number_in(word),
        }
    }

    pub fn number_in(&self, word: &Word) -> Amount {
        if self.is_templated(&word.value) {
            return Amount::Unknown;
        }

        units::number(&self.value_of(word))
            .filter(|number| number.is_finite())
            .map_or(Amount::Unknown, Amount::Is)
    }

    pub fn is_templated(&self, range: &Range<usize>) -> bool {
        !self.read.templates.is_empty() && self.read.is_templated(range)
    }

    pub fn shown(&self, range: &Range<usize>) -> String {
        String::from_utf8_lossy(&self.line[range.clone()]).into_owned()
    }

    pub fn range(&self) -> Range<usize> {
        self.statement.range.clone()
    }

    pub fn range_of(&self, name: &str) -> Range<usize> {
        self.word(name)
            .map_or_else(|| self.range(), |word| word.range.clone())
    }
}
