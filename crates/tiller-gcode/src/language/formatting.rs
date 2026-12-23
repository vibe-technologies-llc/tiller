use std::ops::Range;

use super::{
    colouring::{Meaning, meaning_of_value},
    line_state::LineState,
    reference::{Entry, Reference},
    syntax::{Form, Line, Statement, is_a_space},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommentGap {
    AsWritten,
    Spaces(u8),
    Column(u16),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FormatOptions {
    pub upper_case: bool,
    pub single_spaces: bool,
    pub no_indentation: bool,
    pub comments: CommentGap,
    pub blank_lines: Option<u32>,
}

impl Default for FormatOptions {
    fn default() -> Self {
        Self {
            upper_case: true,
            single_spaces: true,
            no_indentation: true,
            comments: CommentGap::Spaces(1),
            blank_lines: Some(1),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    pub range: Range<usize>,
    pub text: String,
}

#[derive(Debug)]
pub struct Formatter<'a> {
    reference: &'a Reference,
    options: FormatOptions,
    state: LineState,
    blank_lines: u32,
}

impl<'a> Formatter<'a> {
    pub fn new(reference: &'a Reference, options: FormatOptions, before: LineState) -> Self {
        Self {
            reference,
            options,
            state: before,
            blank_lines: 0,
        }
    }

    pub fn text(&mut self, text: &[u8]) -> Vec<Edit> {
        let mut edits = Vec::new();
        let mut start = 0;

        for line in text.split_inclusive(|byte| *byte == b'\n') {
            edits.extend(self.line(line).into_iter().map(|edit| Edit {
                range: start + edit.range.start..start + edit.range.end,
                ..edit
            }));

            start += line.len();
        }

        edits
    }

    pub fn line(&mut self, line: &[u8]) -> Vec<Edit> {
        let before = self.state;
        let read = Line::read(line, before);

        self.state = read.after;

        if before.open_template().is_some() {
            self.blank_lines = 0;

            return Vec::new();
        }

        if line.iter().all(|byte| is_a_space(*byte)) {
            return self.blank_line(&read, line.len());
        }

        self.blank_lines = 0;

        let [statement] = read.statements.as_slice() else {
            return Vec::new();
        };

        self.statement(line, &read, statement, before)
            .unwrap_or_default()
    }

    fn blank_line(&mut self, read: &Line, length: usize) -> Vec<Edit> {
        self.blank_lines = self.blank_lines.saturating_add(1);

        let is_one_too_many = self
            .options
            .blank_lines
            .is_some_and(|allowed| self.blank_lines > allowed);

        let mut edits = Edits::default();

        if is_one_too_many {
            edits.replace(0..length, String::new());
        } else {
            edits.replace(0..read.end, String::new());
        }

        edits.made
    }

    fn statement(
        &self,
        line: &[u8],
        read: &Line,
        statement: &Statement,
        before: LineState,
    ) -> Option<Vec<Edit>> {
        let is_touchable = matches!(statement.form, Form::Lettered | Form::Spelled)
            && statement.number.is_none()
            && statement.checksum.is_none()
            && !read.has_statement_tags()
            && read.after.open_template().is_none();

        if !is_touchable {
            return None;
        }

        let entry = self.reference.entry_of(line, statement);

        if let Some(Entry::Known(known)) = entry
            && known.is_taken_as_written
        {
            return None;
        }

        let mut edits = Edits::default();

        if self.options.no_indentation && !before.is_in_a_macro() {
            edits.replace(0..statement.range.start, String::new());
        }

        self.write_name(&mut edits, line, &statement.name);

        if can_be_spaced(line, read, statement, entry) {
            self.space_words(&mut edits, line, read, statement);

            if let Some(comment) = read.comment {
                self.place_comment(&mut edits, line, statement, comment, before);
            }
        }

        let written = &line[..read.end];
        let kept = written.len()
            - written
                .iter()
                .rev()
                .take_while(|byte| is_a_space(**byte))
                .count();

        edits.replace(kept..read.end, String::new());

        Some(edits.made)
    }

    fn write_name(&self, edits: &mut Edits, line: &[u8], name: &Range<usize>) {
        let written = &line[name.clone()];

        let is_plain = written
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.'));

        if self.options.upper_case && is_plain && written.iter().any(u8::is_ascii_lowercase) {
            edits.replace(
                name.clone(),
                String::from_utf8_lossy(written).to_ascii_uppercase(),
            );
        }
    }

    fn space_words(&self, edits: &mut Edits, line: &[u8], read: &Line, statement: &Statement) {
        let mut end = statement.name.end;

        for word in &statement.words {
            let gap = end..word.range.start;
            let follows_a_template = gap.is_empty() && read.is_templated(&(end - 1..end));

            if self.options.single_spaces && !follows_a_template {
                edits.space(line, gap, " ");
            }

            self.write_name(edits, line, &word.name);

            let may_be_joined = statement.form == Form::Lettered && !read.is_templated(&word.value);

            if self.options.single_spaces && may_be_joined {
                edits.space(line, word.equals(), "");
            }

            end = word.range.end;
        }
    }

    fn place_comment(
        &self,
        edits: &mut Edits,
        line: &[u8],
        statement: &Statement,
        comment: usize,
        before: LineState,
    ) {
        let gap = statement.range.end..comment;
        let begins_a_comment_only_for_klipper =
            before.is_in_a_macro() && line[comment] == b';' && gap.is_empty();

        if begins_a_comment_only_for_klipper {
            return;
        }

        let fewest = usize::from(before.is_in_a_macro());

        let spaces = match self.options.comments {
            CommentGap::AsWritten => return,
            CommentGap::Spaces(spaces) => usize::from(spaces).max(fewest),
            CommentGap::Column(column) => usize::from(column)
                .saturating_sub(edits.moved(gap.start))
                .max(1),
        };

        edits.space(line, gap, &" ".repeat(spaces));
    }
}

fn can_be_spaced(
    line: &[u8],
    read: &Line,
    statement: &Statement,
    entry: Option<Entry<'_>>,
) -> bool {
    let is_klippers = matches!(entry, Some(Entry::Known(known)) if known.is_taken_by_klipper());

    let end = read.comment.unwrap_or(statement.range.end);

    let is_plain = line[statement.range.start..end]
        .iter()
        .all(|byte| matches!(byte, b' '..=b'~' | b'\t'));

    let is_every_template_in_a_value = read
        .templates
        .iter()
        .filter(|template| template.range.end <= statement.range.end)
        .all(|template| {
            statement.words.iter().any(|word| {
                word.value.start <= template.range.start && template.range.end <= word.value.end
            })
        });

    is_klippers
        && is_plain
        && is_every_template_in_a_value
        && statement
            .words
            .iter()
            .all(|word| meaning_of_value(line, read, entry, word) != Meaning::Refused)
}

#[derive(Default)]
struct Edits {
    made: Vec<Edit>,
}

impl Edits {
    fn replace(&mut self, range: Range<usize>, text: String) {
        if !range.is_empty() || !text.is_empty() {
            self.made.push(Edit { range, text });
        }
    }

    fn space(&mut self, line: &[u8], gap: Range<usize>, wanted: &str) {
        let written = &line[gap.clone()];

        if written.iter().all(|byte| is_a_space(*byte)) && written != wanted.as_bytes() {
            self.replace(gap, wanted.to_owned());
        }
    }

    fn moved(&self, place: usize) -> usize {
        self.made.iter().fold(place, |place, edit| {
            place.saturating_sub(edit.range.len()) + edit.text.len()
        })
    }
}

pub fn apply(text: &[u8], edits: &[Edit]) -> Vec<u8> {
    let mut edited = Vec::with_capacity(text.len());
    let mut at = 0;

    for edit in edits {
        edited.extend_from_slice(&text[at..edit.range.start]);
        edited.extend_from_slice(edit.text.as_bytes());
        at = edit.range.end;
    }

    edited.extend_from_slice(&text[at..]);

    edited
}
