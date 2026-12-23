use std::{borrow::Cow, ops::Range};

use super::{
    line_state::LineState,
    templates::{self, EXPRESSION_BYTE, STATEMENT_BYTE, Template},
};

const WITH_A_TEXT: [&str; 3] = ["M117", "M118", "M23"];
const LETTERS_THAT_BEGIN_AN_INSTRUCTION: [u8; 3] = *b"GMT";
const DELETE: u8 = 0x7f;
const SHORTEST_SPELLED_INSTRUCTION: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Lettered,
    Spelled,
    WithText,
    Templated,
    Nothing,
    Unreadable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    NoEqualsSign,
    OpenQuote,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Word {
    pub range: Range<usize>,
    pub name: Range<usize>,
    pub value: Range<usize>,
    pub fault: Option<Fault>,
}

impl Word {
    pub fn equals(&self) -> Range<usize> {
        self.name.end..self.value.start
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Statement {
    pub form: Form,
    pub number: Option<Range<usize>>,
    pub name: Range<usize>,
    pub words: Vec<Word>,
    pub text: Option<Range<usize>>,
    pub checksum: Option<Range<usize>>,
    pub range: Range<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub statements: Vec<Statement>,
    pub templates: Vec<Template>,
    pub comment: Option<usize>,
    pub end: usize,
    pub after: LineState,
}

impl Line {
    pub fn read(line: &[u8], before: LineState) -> Self {
        let end = end_of_text(line);

        let text = without_our_own_marks(&line[..end]);

        if !before.is_in_a_macro() {
            return Self {
                after: before.after(line),
                ..Self::parse(&text, end, Vec::new())
            };
        }

        let cut = end_of_configuration(&text);
        let scanned = templates::scan(&text[..cut], before.open_template());

        let masked = templates::mask(&text[..cut], &scanned.found);
        let parsed = Self::parse(&masked, end, scanned.found);

        Self {
            comment: parsed.comment.or((cut < end).then_some(cut)),
            after: LineState::with_template(scanned.open),
            ..parsed
        }
    }

    fn parse(text: &[u8], end: usize, templates: Vec<Template>) -> Self {
        let mut statements = Vec::new();
        let mut comment = None;
        let mut at = 0;

        while comment.is_none() {
            at = skip(text, at, is_a_gap);

            match text.get(at) {
                None => break,
                Some(b';') => comment = Some(at),

                Some(_) => {
                    let mut reader = Reader { text, at, comment };

                    let statement = reader.statement();

                    at = reader.at;
                    comment = reader.comment;
                    statements.push(statement);
                }
            }
        }

        Self {
            statements,
            templates,
            comment,
            end,
            after: LineState::FILE,
        }
    }

    pub fn has_statement_tags(&self) -> bool {
        self.templates
            .iter()
            .any(|template| template.kind == templates::Kind::Statement)
    }

    pub fn is_templated(&self, range: &Range<usize>) -> bool {
        self.templates
            .iter()
            .any(|template| template.range.start < range.end && range.start < template.range.end)
    }
}

struct Reader<'a> {
    text: &'a [u8],
    at: usize,
    comment: Option<usize>,
}

impl Reader<'_> {
    fn statement(&mut self) -> Statement {
        let start = self.at;
        let code_end = skip(self.text, start, |byte| byte != b';');

        let mut statement = Statement {
            form: Form::Unreadable,
            number: None,
            name: start..start,
            words: Vec::new(),
            text: None,
            checksum: None,
            range: start..start,
        };

        let mut first = next_word(self.text, start, code_end);

        if let Some(word) = &first
            && self.text[word.name.clone()].eq_ignore_ascii_case(b"N")
            && word.name.start == start
        {
            let number = word.range.clone();

            first = next_word(self.text, word.end, code_end);
            statement.number = Some(number.clone());

            if first.is_none() {
                statement.form = Form::Nothing;
                statement.name = number.end..number.end;

                return self.finish(statement, code_end);
            }
        }

        let named = if self.text[start] == EXPRESSION_BYTE {
            let name = start..skip(self.text, start, |byte| !is_a_gap(byte) && byte != b';');

            Some((Form::Templated, name))
        } else {
            first
                .filter(|word| statement.number.is_some() || word.name.start == start)
                .and_then(|word| self.name_of(&word))
        };

        let Some((form, name)) = named else {
            let from = statement.number.as_ref().map_or(start, |number| number.end);

            statement.name = trimmed(self.text, from..code_end);

            return self.finish(statement, code_end);
        };

        self.at = name.end;
        statement.form = form;
        statement.name = name;

        match form {
            Form::Spelled => self.read_spelled_words(&mut statement),

            Form::WithText => {
                let mut text = self.at..self.text.len();

                if self.text.get(text.start).copied().is_some_and(is_a_space) {
                    text.start += 1;
                }

                text.end = skip_back(self.text, text.clone());

                if statement.number.is_some() {
                    statement.checksum = checksum_at_the_end(&self.text[..text.end], text.start);
                    text.end = statement
                        .checksum
                        .as_ref()
                        .map_or(text.end, |checksum| checksum.start);
                }

                statement.text = Some(text);
                self.at = self.text.len();
            }

            Form::Templated if self.text[self.at..code_end].contains(&b'=') => {
                self.read_spelled_words(&mut statement);

                for word in &mut statement.words {
                    word.fault = None;
                }
            }

            Form::Lettered | Form::Templated => {
                self.read_lettered_words(&mut statement, code_end);
            }

            Form::Nothing | Form::Unreadable => self.at = code_end,
        }

        let end = self.at;

        self.finish(statement, end)
    }

    fn finish(&mut self, mut statement: Statement, code_end: usize) -> Statement {
        self.at = self.at.max(code_end);

        if self
            .text
            .get(code_end)
            .is_some_and(|byte| is_a_commenter(*byte))
        {
            self.comment = Some(code_end);
        }

        let last_word_ends = statement.words.last().map_or(0, |word| word.range.end);

        statement.range.end =
            skip_back(self.text, statement.range.start..code_end).max(last_word_ends);

        statement
    }

    fn name_of(&self, word: &Piece) -> Option<(Form, Range<usize>)> {
        let whole = word.name.start..skip_back(self.text, word.range.clone());
        let until_a_gap = whole.start..skip_in(self.text, &whole, |byte| !is_a_gap(byte));

        let rest = until_a_gap.end..whole.end;

        let is_only_templates = self.text[rest]
            .iter()
            .all(|byte| is_a_gap(*byte) || *byte == EXPRESSION_BYTE);

        if WITH_A_TEXT
            .iter()
            .any(|name| self.text[until_a_gap.clone()].eq_ignore_ascii_case(name.as_bytes()))
        {
            return Some((Form::WithText, until_a_gap));
        }

        if !is_only_templates {
            return None;
        }

        if self.text[until_a_gap.clone()].contains(&EXPRESSION_BYTE) {
            return Some((Form::Templated, until_a_gap));
        }

        let form = form_of(&self.text[until_a_gap.clone()])?;

        Some((form, until_a_gap))
    }

    fn read_lettered_words(&mut self, statement: &mut Statement, code_end: usize) {
        let mut last_end = self.at;

        while let Some(word) = next_word(self.text, self.at, code_end) {
            let after_a_tag = self.text[last_end..word.name.start].contains(&STATEMENT_BYTE);

            if after_a_tag && begins_an_instruction(&self.text[word.name.start..code_end]) {
                self.at = word.name.start;
                return;
            }

            if self.text[word.name.start] == b'*' {
                statement.checksum = Some(word.range.clone());
            } else {
                let start = skip_in(self.text, &word.value, is_a_gap);
                let value = without_loose_templates(self.text, start..word.range.end.max(start));

                statement.words.push(Word {
                    range: word.name.start..value.end.max(word.name.end),
                    name: word.name.clone(),
                    value,
                    fault: None,
                });
            }

            self.at = word.end;
            last_end = word.range.end;
        }

        self.at = code_end;
    }

    fn read_spelled_words(&mut self, statement: &mut Statement) {
        let last = skip_back(self.text, self.at..self.text.len());

        if statement.number.is_some() {
            statement.checksum = checksum_at_the_end(&self.text[..last], self.at);
        }

        let end = statement
            .checksum
            .as_ref()
            .map_or(last, |checksum| checksum.start);

        loop {
            let gap = self.at;

            self.at = skip(&self.text[..end], self.at, is_a_gap);

            match self.text[..end].get(self.at) {
                None => {
                    self.at = self.text.len();
                    return;
                }

                Some(byte) if is_a_commenter(*byte) => {
                    self.comment = Some(self.at);
                    return;
                }

                Some(_) => {}
            }

            let after_a_tag = self.text[gap..self.at].contains(&STATEMENT_BYTE);

            if after_a_tag && begins_an_instruction(&self.text[self.at..end]) {
                return;
            }

            if let Some(word) = self.spelled_word(end) {
                statement.words.push(word);
            }
        }
    }

    fn spelled_word(&mut self, end: usize) -> Option<Word> {
        let start = self.at;
        let mut quote = None;
        let mut equals = None;
        let mut is_cut = false;

        while self.at < end {
            let byte = self.text[self.at];

            match quote {
                Some(b'"') if byte == b'\\' => self.at += 1,
                Some(open) if byte == open => quote = None,
                None if is_a_gap(byte) || is_a_commenter(byte) => break,
                None if byte == b'"' || byte == b'\'' => quote = Some(byte),

                None if byte == b'\\' => {
                    self.at += 1;
                    is_cut = self.at >= end;
                }

                _ => {}
            }

            if byte == b'=' && equals.is_none() {
                equals = Some(self.at);
            }

            self.at += 1;
        }

        self.at = self.at.min(end);

        let range = start..self.at;

        if self.text[range.clone()]
            .iter()
            .all(|byte| *byte == EXPRESSION_BYTE)
        {
            return None;
        }

        let is_templated = self.text[range.clone()].contains(&EXPRESSION_BYTE);

        let fault = if quote.is_some() || is_cut {
            Some(Fault::OpenQuote)
        } else if equals.is_none() && !is_templated {
            Some(Fault::NoEqualsSign)
        } else {
            None
        };

        Some(Word {
            name: start..equals.unwrap_or(self.at),
            value: equals.map_or(self.at, |equals| equals + 1)..self.at,
            range,
            fault,
        })
    }
}

struct Piece {
    range: Range<usize>,
    name: Range<usize>,
    value: Range<usize>,
    end: usize,
}

fn next_word(text: &[u8], from: usize, end: usize) -> Option<Piece> {
    let start = skip_in(text, &(from..end), |byte| !begins_a_word(byte));

    if start >= end {
        return None;
    }

    let name_end = if text[start] == b'*' {
        start + 1
    } else {
        skip_in(text, &(start..end), |byte| {
            byte.is_ascii_alphabetic() || byte == b'_'
        })
    };

    let word_end = skip_in(text, &(name_end..end), |byte| !begins_a_word(byte));
    let value_end = skip_back(text, name_end..word_end);

    Some(Piece {
        range: start..value_end,
        name: start..name_end,
        value: name_end..value_end,
        end: word_end,
    })
}

fn begins_a_word(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || matches!(byte, b'_' | b'*')
}

pub fn form_of(name: &[u8]) -> Option<Form> {
    let letters = name
        .iter()
        .take_while(|byte| byte.is_ascii_alphabetic() || **byte == b'_')
        .count();
    let (word, rest) = name.split_at(letters);

    if word.is_empty() {
        return None;
    }

    if word.len() == 1 && rest.first().is_some_and(u8::is_ascii_digit) {
        let has_one_dot_at_most = rest.split(|byte| *byte == b'.').count() <= 2;

        return (word[0] != b'_'
            && has_one_dot_at_most
            && rest
                .iter()
                .all(|byte| byte.is_ascii_digit() || *byte == b'.'))
        .then_some(Form::Lettered);
    }

    rest.iter().all(u8::is_ascii_digit).then_some(Form::Spelled)
}

fn begins_an_instruction(text: &[u8]) -> bool {
    let length = text
        .iter()
        .take_while(|byte| !is_a_gap(**byte) && !is_a_commenter(**byte))
        .count();
    let name = &text[..length];

    match form_of(name) {
        Some(Form::Lettered) => {
            LETTERS_THAT_BEGIN_AN_INSTRUCTION.contains(&name[0].to_ascii_uppercase())
        }

        Some(Form::Spelled) => name.len() >= SHORTEST_SPELLED_INSTRUCTION,
        _ => false,
    }
}

fn checksum_at_the_end(text: &[u8], from: usize) -> Option<Range<usize>> {
    let star = from + text.get(from..)?.iter().rposition(|byte| *byte == b'*')?;
    let digits = &text[star + 1..];

    (!digits.is_empty() && digits.iter().all(u8::is_ascii_digit)).then_some(star..text.len())
}

fn without_loose_templates(text: &[u8], value: Range<usize>) -> Range<usize> {
    let first = skip_in(text, &value, |byte| !is_a_gap(byte));

    let rest_is_loose = text[first..value.end]
        .iter()
        .all(|byte| is_a_gap(*byte) || *byte == EXPRESSION_BYTE);

    if rest_is_loose {
        value.start..first
    } else {
        value
    }
}

fn without_our_own_marks(text: &[u8]) -> Cow<'_, [u8]> {
    let is_ours = |byte: &u8| matches!(*byte, EXPRESSION_BYTE | STATEMENT_BYTE);

    if !text.iter().any(is_ours) {
        return Cow::Borrowed(text);
    }

    Cow::Owned(
        text.iter()
            .map(|byte| if is_ours(byte) { DELETE } else { *byte })
            .collect(),
    )
}

pub fn end_of_text(line: &[u8]) -> usize {
    let ended = line.strip_suffix(b"\n").unwrap_or(line);

    ended.strip_suffix(b"\r").unwrap_or(ended).len()
}

pub fn end_of_configuration(line: &[u8]) -> usize {
    let mut after_a_space = true;

    line.iter()
        .position(|&byte| {
            let begins_a_comment = byte == b'#' || (byte == b';' && after_a_space);

            after_a_space = is_a_space(byte);
            begins_a_comment
        })
        .unwrap_or(line.len())
}

pub fn is_a_space(byte: u8) -> bool {
    matches!(byte, b' ' | 9..=13 | 0x1c..=0x1f)
}

fn is_a_gap(byte: u8) -> bool {
    is_a_space(byte) || byte == STATEMENT_BYTE
}

fn is_a_commenter(byte: u8) -> bool {
    matches!(byte, b';' | b'#')
}

fn skip(text: &[u8], from: usize, passes: impl Fn(u8) -> bool) -> usize {
    skip_in(text, &(from..text.len()), passes)
}

fn skip_in(text: &[u8], range: &Range<usize>, passes: impl Fn(u8) -> bool) -> usize {
    text.get(range.clone()).map_or(range.end, |part| {
        range.start + part.iter().take_while(|byte| passes(**byte)).count()
    })
}

fn skip_back(text: &[u8], range: Range<usize>) -> usize {
    text.get(range.clone()).map_or(range.start, |part| {
        range.end
            - part
                .iter()
                .rev()
                .take_while(|byte| is_a_gap(**byte))
                .count()
    })
}

fn trimmed(text: &[u8], range: Range<usize>) -> Range<usize> {
    let start = skip_in(text, &range, is_a_gap);

    start..skip_back(text, start..range.end)
}

pub fn unquoted(value: &[u8]) -> Cow<'_, str> {
    if !value
        .iter()
        .any(|byte| matches!(byte, b'"' | b'\'' | b'\\'))
    {
        return String::from_utf8_lossy(value);
    }

    let mut plain = Vec::with_capacity(value.len());
    let mut quote = None;
    let mut bytes = value.iter().copied();

    while let Some(byte) = bytes.next() {
        match quote {
            None if byte == b'"' || byte == b'\'' => quote = Some(byte),
            None if byte == b'\\' => plain.extend(bytes.next()),
            Some(open) if byte == open => quote = None,

            Some(b'"') if byte == b'\\' => match bytes.next() {
                Some(escaped @ (b'"' | b'\\')) => plain.push(escaped),
                Some(other) => plain.extend([b'\\', other]),
                None => plain.push(b'\\'),
            },

            _ => plain.push(byte),
        }
    }

    Cow::Owned(String::from_utf8_lossy(&plain).into_owned())
}
