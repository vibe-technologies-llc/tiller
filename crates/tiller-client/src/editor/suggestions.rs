use std::ops::Range;

use tiller_gcode::language::{Absent, Instruction, LineState, Meaning, Parameter};

use super::knowledge::EditorKnowledge;
use crate::{Completion, command_line::best};

const PARTS_OF_A_MACRO: char = '_';
const LONGEST_LINE: usize = 1024;

#[derive(Debug, Default)]
pub struct Suggestions {
    list: Vec<Completion>,
    reached: Option<usize>,
}

struct Known {
    name: String,
    words: String,
    writes: String,
}

pub struct AskedAt<'a> {
    pub line: &'a [u8],
    pub before: LineState,
    pub caret: usize,
    pub was_just_completed: bool,
}

impl Suggestions {
    pub const TITLE: &str = "Suggestions";

    pub fn list(&self) -> &[Completion] {
        &self.list
    }

    pub fn reached(&self) -> Option<usize> {
        self.reached
    }

    pub fn is_open(&self) -> bool {
        !self.list.is_empty()
    }

    pub fn in_words(&self) -> Option<String> {
        match self.list.len() {
            0 => None,
            1 => Some("1 suggestion. Arrow down to choose.".to_owned()),
            count => Some(format!("{count} suggestions. Arrow down to choose.")),
        }
    }

    pub(super) fn close(&mut self) -> bool {
        let was_open = self.is_open();

        *self = Self::default();
        was_open
    }

    pub(super) fn go_down(&mut self) {
        let next = self.reached.map_or(0, |reached| reached + 1);

        self.reached = Some(next.min(self.list.len().saturating_sub(1)));
    }

    pub(super) fn go_up(&mut self) {
        self.reached = self.reached.and_then(|reached| reached.checked_sub(1));
    }

    pub(super) fn suggest_configuration(
        &mut self,
        line: &[u8],
        caret: usize,
        above: &[u8],
        knowledge: &EditorKnowledge,
    ) {
        self.close();

        let Ok(line) = str::from_utf8(line) else {
            return;
        };
        let Some((before, after)) = line.split_at_checked(caret) else {
            return;
        };

        if !after.is_empty() || line.len() > LONGEST_LINE {
            return;
        }

        let (names, query, suffix, words) = if let Some(query) = before.strip_prefix('[') {
            (
                knowledge.sections.keys().collect::<Vec<_>>(),
                query,
                "]",
                "Section on this printer",
            )
        } else {
            let section = above
                .rsplit(|byte| *byte == b'\n')
                .filter_map(|line| str::from_utf8(line).ok())
                .find_map(|line| {
                    line.strip_prefix('[')?
                        .split_once(']')
                        .map(|(name, _)| name)
                });

            let Some(options) = section.and_then(|name| knowledge.sections.get(name)) else {
                return;
            };
            (
                options.iter().collect(),
                before,
                ": ",
                "Option on this printer",
            )
        };

        if query.is_empty()
            || !query
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b' '))
        {
            return;
        }

        self.list = best(names.into_iter(), query, String::as_str)
            .into_iter()
            .map(|(name, found)| Completion {
                name: name.clone(),
                words: words.to_owned(),
                writes: format!("{name}{suffix}"),
                replaces: caret - query.len()..caret,
                found,
            })
            .collect();
    }

    pub(super) fn suggest(&mut self, asked: &AskedAt<'_>, knowledge: &EditorKnowledge) {
        self.reached = None;
        self.list = suggested(asked, knowledge).unwrap_or_default();
    }
}

fn suggested(asked: &AskedAt<'_>, knowledge: &EditorKnowledge) -> Option<Vec<Completion>> {
    if asked.line.len() > LONGEST_LINE {
        return None;
    }

    let line = str::from_utf8(asked.line).ok()?;
    let (before, after) = line.split_at_checked(asked.caret)?;

    let (spans, _) = knowledge.reference.colour(asked.line, asked.before);
    let is_out_of_place = spans
        .iter()
        .filter(|span| span.range.start < asked.caret && asked.caret <= span.range.end)
        .any(|span| {
            matches!(
                span.meaning,
                Meaning::Comment
                    | Meaning::Feature
                    | Meaning::Layer
                    | Meaning::Object
                    | Meaning::Picture
                    | Meaning::Setting
                    | Meaning::Template
            )
        });

    if is_out_of_place {
        return None;
    }

    let start = before
        .rfind(char::is_whitespace)
        .map_or(0, |gap| gap + 1)
        .min(before.len());
    let end = asked.caret + after.find(char::is_whitespace).unwrap_or(after.len());

    let word = start..end;
    let query = &before[start..];
    let earlier = before[..start].trim();

    if earlier.is_empty() {
        (!query.is_empty()).then(|| instructions(query, &word, knowledge))
    } else {
        let others = [&line[..start], &line[end..]].concat();

        parameters(query, &word, &others, asked.was_just_completed, knowledge)
    }
}

fn instructions(query: &str, word: &Range<usize>, knowledge: &EditorKnowledge) -> Vec<Completion> {
    let klippers = knowledge
        .reference
        .instructions()
        .filter(|known| known.is_taken_by_klipper() && knowledge.has(known.name))
        .map(|known| Known {
            name: known.name.to_owned(),
            words: known.summary.to_owned(),
            writes: written(known.name, known.parameters().next().is_some()),
        });
    let own = knowledge.reference.own_instructions().iter().map(|own| {
        let name = own.name.to_uppercase();

        Known {
            words: own.summary().to_owned(),
            writes: written(&name, !own.parameters.is_empty()),
            name,
        }
    });
    let others = knowledge
        .vocabulary
        .commands()
        .iter()
        .filter(|command| knowledge.reference.entry(&command.name).is_none())
        .map(|command| Known {
            name: command.name.clone(),
            words: command.words.clone(),
            writes: written(&command.name, !command.parameters.is_empty()),
        });

    let all: Vec<_> = klippers
        .chain(own)
        .chain(others)
        .filter(|known| {
            !known.name.starts_with(PARTS_OF_A_MACRO) || query.starts_with(PARTS_OF_A_MACRO)
        })
        .collect();

    completions(&all, query, word)
}

fn parameters(
    query: &str,
    word: &Range<usize>,
    others: &str,
    was_just_completed: bool,
    knowledge: &EditorKnowledge,
) -> Option<Vec<Completion>> {
    let mut words = others.split_whitespace();

    let name = words.next()?;

    let is_lettered = is_a_letter_and_a_number(name);
    let is_asked_for = was_just_completed || !query.is_empty() && !is_lettered;

    if !is_asked_for || query.contains('=') {
        return None;
    }

    let given: Vec<_> = words
        .map(|word| match word.split_once('=') {
            Some((name, _)) => name,
            None => word.get(..1).unwrap_or_default(),
        })
        .collect();
    let is_left = |known: &Known| {
        !given
            .iter()
            .any(|given| given.eq_ignore_ascii_case(&known.name))
    };

    let left: Vec<_> = match knowledge.reference.entry(name)? {
        tiller_gcode::language::Entry::Known(known) => {
            of_klippers(known, is_lettered).filter(is_left).collect()
        }

        tiller_gcode::language::Entry::Own(own) => own
            .parameters
            .iter()
            .map(|parameter| Known {
                name: parameter.name.to_uppercase(),
                words: parameter.default.as_ref().map_or_else(
                    || "A parameter of the macro".to_owned(),
                    |default| format!("{default} unless given"),
                ),
                writes: assigned(&parameter.name.to_uppercase(), is_lettered),
            })
            .filter(is_left)
            .collect(),
    };

    Some(completions(&left, query, word))
}

fn of_klippers(known: &Instruction, is_lettered: bool) -> impl Iterator<Item = Known> {
    known.parameters().map(move |parameter| Known {
        name: parameter.name.trim_end_matches('*').to_owned(),
        words: about(parameter),
        writes: assigned(parameter.name.trim_end_matches('*'), is_lettered),
    })
}

fn about(parameter: &Parameter) -> String {
    match parameter.absent {
        Absent::Value(value) => format!("{} ({value} unless given)", parameter.meaning),
        Absent::Refused => format!("{} (needed)", parameter.meaning),
        _ => parameter.meaning.to_owned(),
    }
}

fn completions(known: &[Known], query: &str, word: &Range<usize>) -> Vec<Completion> {
    let found = if query.is_empty() {
        known.iter().map(|known| (known, 0..0)).collect()
    } else {
        best(known.iter(), query, |known| &known.name)
    };

    let is_there_already =
        matches!(found.as_slice(), [(only, _)] if only.name.eq_ignore_ascii_case(query));

    if is_there_already {
        return Vec::new();
    }

    found
        .into_iter()
        .map(|(known, found)| Completion {
            name: known.name.clone(),
            words: known.words.clone(),
            found,
            replaces: word.clone(),
            writes: known.writes.clone(),
        })
        .collect()
}

fn written(name: &str, takes_parameters: bool) -> String {
    if takes_parameters {
        format!("{name} ")
    } else {
        name.to_owned()
    }
}

fn assigned(name: &str, is_lettered: bool) -> String {
    if is_lettered {
        name.to_owned()
    } else {
        format!("{name}=")
    }
}

fn is_a_letter_and_a_number(name: &str) -> bool {
    let mut signs = name.chars();

    signs
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic())
        && name.len() > 1
        && signs.all(|sign| sign.is_ascii_digit() || sign == '.')
}
