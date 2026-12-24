use std::ops::Range;

use super::{
    LINE_BREAK_AS_SHOWN,
    vocabulary::{KnownCommand, Vocabulary},
    word_around,
};
use crate::MacroParameter;

const MOST: usize = 50;
const BETWEEN_WORDS: char = '_';
const COMMENT: char = ';';

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Completion {
    pub name: String,
    pub words: String,
    pub found: Range<usize>,
    pub(crate) replaces: Range<usize>,
    pub(crate) writes: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Fit {
    Whole,
    Start,
    StartOfAWord,
    Middle,
}

impl Completion {
    pub fn around_the_found(&self) -> [&str; 3] {
        [
            &self.name[..self.found.start],
            &self.name[self.found.clone()],
            &self.name[self.found.end..],
        ]
    }
}

pub fn completions(text: &str, cursor: usize, vocabulary: &Vocabulary) -> Vec<Completion> {
    let line_start = text[..cursor]
        .rfind(LINE_BREAK_AS_SHOWN)
        .map_or(0, |at| at + LINE_BREAK_AS_SHOWN.len());
    let line_end = text[cursor..]
        .find(LINE_BREAK_AS_SHOWN)
        .map_or(text.len(), |at| cursor + at);

    let line = &text[line_start..line_end];
    let within = cursor - line_start;

    if line[..within].contains(COMMENT) {
        return Vec::new();
    }

    let word = word_around(line, within);
    let query = &line[word.start..within];
    let replaces = line_start + word.start..line_start + word.end;
    let before = line[..word.start].trim();

    if before.is_empty() {
        commands(query, replaces, vocabulary)
    } else {
        let others = [&line[..word.start], &line[word.end..]].concat();

        parameters(query, replaces, &others, vocabulary)
    }
}

fn commands(query: &str, replaces: Range<usize>, vocabulary: &Vocabulary) -> Vec<Completion> {
    if query.is_empty() {
        return Vec::new();
    }

    let offered = vocabulary
        .commands()
        .iter()
        .filter(|command| !command.is_private() || query.starts_with(BETWEEN_WORDS));

    best(offered, query, |command| &command.name)
        .into_iter()
        .map(|(command, found)| Completion {
            name: command.name.clone(),
            words: command.words.clone(),
            found,
            replaces: replaces.clone(),
            writes: written(command),
        })
        .collect()
}

fn parameters(
    query: &str,
    replaces: Range<usize>,
    others: &str,
    vocabulary: &Vocabulary,
) -> Vec<Completion> {
    let mut words = others.split_whitespace();

    let command = words.next().and_then(|name| vocabulary.command(name));
    let given: Vec<_> = words
        .filter_map(|word| word.split_once('=').map(|(name, _)| name))
        .collect();

    let Some(command) = command.filter(|_| !query.contains('=')) else {
        return Vec::new();
    };
    let left = command.parameters.iter().filter(|parameter| {
        !given
            .iter()
            .any(|name| name.eq_ignore_ascii_case(&parameter.name))
    });

    let found: Vec<(&MacroParameter, _)> = if query.is_empty() {
        left.map(|parameter| (parameter, 0..0)).collect()
    } else {
        best(left, query, |parameter| &parameter.name)
    };

    found
        .into_iter()
        .map(|(parameter, found)| Completion {
            name: parameter.name.clone(),
            words: match &parameter.default {
                Some(default) => format!("{default} unless given"),
                None => "A parameter of the macro".to_owned(),
            },
            found,
            replaces: replaces.clone(),
            writes: format!("{}=", parameter.name),
        })
        .collect()
}

fn written(command: &KnownCommand) -> String {
    if command.parameters.is_empty() {
        command.name.clone()
    } else {
        format!("{} ", command.name)
    }
}

pub(crate) fn best<'a, T>(
    offered: impl Iterator<Item = &'a T>,
    query: &str,
    name: impl Fn(&T) -> &str,
) -> Vec<(&'a T, Range<usize>)> {
    let query = query.to_ascii_uppercase();
    let mut found: Vec<_> = offered
        .filter_map(|one| {
            let (fit, range) = fit(&name(one).to_ascii_uppercase(), &query)?;

            Some((fit, one, range))
        })
        .collect();

    found.sort_by(|(left_fit, left, _), (right_fit, right, _)| {
        (left_fit, name(left)).cmp(&(right_fit, name(right)))
    });
    found.truncate(MOST);

    found
        .into_iter()
        .map(|(_, one, range)| (one, range))
        .collect()
}

fn fit(name: &str, query: &str) -> Option<(Fit, Range<usize>)> {
    let anywhere = name.find(query)?;
    let at_a_word = name
        .match_indices(query)
        .map(|(at, _)| at)
        .find(|at| name[..*at].ends_with(BETWEEN_WORDS));

    let (fit, at) = match (anywhere, at_a_word) {
        (0, _) if name.len() == query.len() => (Fit::Whole, 0),
        (0, _) => (Fit::Start, 0),
        (_, Some(at)) => (Fit::StartOfAWord, at),
        (at, None) => (Fit::Middle, at),
    };

    Some((fit, at..at + query.len()))
}
