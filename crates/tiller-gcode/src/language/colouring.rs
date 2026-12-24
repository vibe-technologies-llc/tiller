use std::ops::Range;

use super::{
    configuration::{ConfigLine, Configuration, ValueKind},
    line_state::{Inside, LineState},
    marks::{self, Mark, SignKind},
    reference::{Entry, Family, Reference},
    syntax::{self, Form, Line, Statement, Word, is_a_space},
    units,
};

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Meaning {
    Blank,
    Section,
    OptionName,
    Pin,
    Autosave,
    Instruction(Family),
    Parameter,
    Equals,
    Number,
    Text,
    LineNumber,
    Checksum,
    Comment,
    Feature,
    Layer,
    Object,
    Picture,
    Setting,
    Template,
    Refused,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    pub range: Range<usize>,
    pub meaning: Meaning,
}

impl Reference {
    pub fn colour(&self, line: &[u8], before: LineState) -> (Vec<Span>, LineState) {
        if let Inside::Configuration(config) = before.0 {
            return self.colour_configuration(line, config);
        }

        let read = Line::read(line, before);
        let mut painter = Painter::of(line);

        for statement in &read.statements {
            self.paint_statement(&mut painter, line, &read, statement);
        }

        if let Some(start) = read.comment {
            let meaning = meaning_of_comment(line, &read, start, before);

            painter.paint(start..read.end, meaning);
        }

        painter.paint(line.len()..line.len(), Meaning::Blank);

        let templates = read
            .templates
            .iter()
            .map(|template| (template.range.clone(), Meaning::Template));
        let spans = overlay(line, painter.spans, templates);
        let spans = overlay(line, spans, unreadable_bytes(line));

        (spans, read.after)
    }

    fn colour_configuration(&self, bytes: &[u8], config: Configuration) -> (Vec<Span>, LineState) {
        let mut painter = Painter::of(bytes);
        let Ok(line) = str::from_utf8(bytes) else {
            painter.paint(0..bytes.len(), Meaning::Refused);
            return (painter.spans, LineState(Inside::Configuration(config)));
        };

        let read = config.read(line);
        let kind = read.after.state.kind();

        match read.part {
            ConfigLine::Saved => painter.paint(0..bytes.len(), Meaning::Autosave),

            ConfigLine::Include(_) | ConfigLine::Section(_) => {
                painter.paint(read.text, Meaning::Section);
            }

            ConfigLine::Unreadable => painter.paint(read.text, Meaning::Refused),
            ConfigLine::Blank | ConfigLine::Comment => {}

            ConfigLine::Option { .. } | ConfigLine::Continued(_) => {
                if let ConfigLine::Option { name, .. } = read.part {
                    let end = read.text.start + name.len();

                    painter.paint(read.text.start..end, Meaning::OptionName);
                    painter.paint(end..read.value.start, Meaning::Equals);
                }

                let offset = read.value.start;
                let value = &line[read.value];

                if kind == ValueKind::Gcode {
                    let (spans, _) =
                        self.colour(value.as_bytes(), LineState::with_template(read.open));

                    for span in spans {
                        painter.paint(
                            offset + span.range.start..offset + span.range.end,
                            span.meaning,
                        );
                    }
                } else if kind == ValueKind::Template {
                    let templates = super::templates::scan(value.as_bytes(), read.open);

                    for template in templates.found {
                        painter.paint(
                            offset + template.range.start..offset + template.range.end,
                            Meaning::Template,
                        );
                    }
                } else {
                    painter.values(value, offset, kind);
                }
            }
        }

        painter.paint(read.comment..bytes.len(), Meaning::Comment);

        (painter.spans, LineState(Inside::Configuration(read.after)))
    }

    fn paint_statement(
        &self,
        painter: &mut Painter<'_>,
        line: &[u8],
        read: &Line,
        statement: &Statement,
    ) {
        if let Some(number) = &statement.number {
            painter.paint(number.clone(), Meaning::LineNumber);
        }

        let entry = self.entry_of(line, statement);

        painter.paint(
            statement.name.clone(),
            meaning_of_name(statement.form, entry),
        );

        if let Some(text) = &statement.text {
            painter.paint(text.clone(), Meaning::Text);
        }

        for word in &statement.words {
            match meaning_of_value(line, read, entry, word) {
                Meaning::Refused if word.fault.is_some() || word.value.is_empty() => {
                    painter.paint(word.range.clone(), Meaning::Refused);
                }

                meaning => {
                    painter.paint(word.name.clone(), Meaning::Parameter);
                    painter.paint(word.equals(), Meaning::Equals);
                    painter.paint(word.value.clone(), meaning);
                }
            }
        }

        if let Some(checksum) = &statement.checksum {
            painter.paint(checksum.clone(), Meaning::Checksum);
        }

        painter.paint(statement.range.end..statement.range.end, Meaning::Blank);
    }

    pub(crate) fn entry_of(&self, line: &[u8], statement: &Statement) -> Option<Entry<'_>> {
        match statement.form {
            Form::Lettered | Form::Spelled | Form::WithText => {
                self.entry(str::from_utf8(&line[statement.name.clone()]).ok()?)
            }

            Form::Templated | Form::Nothing | Form::Unreadable => None,
        }
    }
}

fn meaning_of_name(form: Form, entry: Option<Entry<'_>>) -> Meaning {
    let unknown = match form {
        Form::Lettered | Form::WithText => Family::Foreign,
        Form::Spelled | Form::Templated => Family::Macro,
        Form::Nothing => return Meaning::Blank,
        Form::Unreadable => return Meaning::Refused,
    };

    Meaning::Instruction(entry.map_or(unknown, |entry| entry.family()))
}

pub(crate) fn meaning_of_value(
    line: &[u8],
    read: &Line,
    entry: Option<Entry<'_>>,
    word: &Word,
) -> Meaning {
    if word.fault.is_some() {
        return Meaning::Refused;
    }

    if read.is_templated(&word.value) {
        return Meaning::Text;
    }

    let value = syntax::unquoted(&line[word.value.clone()]);

    let is_accepted = match entry {
        Some(Entry::Known(known)) if known.is_taken_by_klipper() => {
            let name = String::from_utf8_lossy(&line[word.name.clone()]);

            known
                .parameter(&name)
                .is_none_or(|parameter| parameter.unit.accepts(&value))
        }

        _ => true,
    };

    if !is_accepted {
        return Meaning::Refused;
    }

    if units::number(&value).is_some_and(f64::is_finite) {
        Meaning::Number
    } else {
        Meaning::Text
    }
}

pub(super) fn meaning_of_comment(
    line: &[u8],
    read: &Line,
    start: usize,
    before: LineState,
) -> Meaning {
    if !read.statements.is_empty() || before.is_in_a_macro() {
        return Meaning::Comment;
    }

    let comment = &line[start..read.end];

    match marks::read(comment) {
        Some(Mark::Feature(_)) => Meaning::Feature,
        Some(Mark::PictureBegins { .. } | Mark::PictureEnds) => Meaning::Picture,
        Some(Mark::Setting { .. } | Mark::SettingsInPieces) => Meaning::Setting,

        Some(Mark::Sign(sign, _)) => match sign.kind {
            SignKind::Layer => Meaning::Layer,
            SignKind::Object => Meaning::Object,
            SignKind::Feature => Meaning::Feature,
            SignKind::Settings => Meaning::Setting,
            SignKind::Picture => Meaning::Picture,
        },

        None if before.is_in_a_picture() && marks::is_picture_data(comment) => Meaning::Picture,
        None => Meaning::Comment,
    }
}

struct Painter<'a> {
    line: &'a [u8],
    spans: Vec<Span>,
    at: usize,
}

impl<'a> Painter<'a> {
    fn of(line: &'a [u8]) -> Self {
        Self {
            line,
            spans: Vec::new(),
            at: 0,
        }
    }

    fn values(&mut self, value: &str, mut offset: usize, kind: ValueKind) {
        for piece in value.split_inclusive([',', ' ', '\t']) {
            let word = piece.trim_end_matches([',', ' ', '\t']);
            let meaning = if kind == ValueKind::Pin {
                Meaning::Pin
            } else if word.parse::<f64>().is_ok_and(f64::is_finite) {
                Meaning::Number
            } else {
                Meaning::Text
            };

            self.paint(offset..offset + word.len(), meaning);
            offset += piece.len();
        }
    }

    fn paint(&mut self, range: Range<usize>, meaning: Meaning) {
        let start = range.start.max(self.at);

        self.paint_what_is_between(start);

        self.push(start..range.end.max(start), meaning);
    }

    fn paint_what_is_between(&mut self, end: usize) {
        let gap = &self.line[self.at..end];
        let is_written = |byte: &u8| !is_a_space(*byte);

        if let (Some(first), Some(last)) = (
            gap.iter().position(is_written),
            gap.iter().rposition(is_written),
        ) {
            let from = self.at;

            self.push(from..from + first, Meaning::Blank);
            self.push(from + first..from + last + 1, Meaning::Text);
        }

        self.push(self.at..end, Meaning::Blank);
    }

    fn push(&mut self, range: Range<usize>, meaning: Meaning) {
        if range.is_empty() {
            return;
        }

        self.at = range.end;
        self.spans.push(Span { range, meaning });
    }
}

fn overlay(
    line: &[u8],
    spans: Vec<Span>,
    marks: impl IntoIterator<Item = (Range<usize>, Meaning)>,
) -> Vec<Span> {
    let mut marks = marks
        .into_iter()
        .filter(|(range, _)| !range.is_empty())
        .peekable();

    if marks.peek().is_none() {
        return spans;
    }

    let mut covered = Painter::of(line);

    for span in spans {
        while covered.at < span.range.end {
            let Some((range, meaning)) = marks.peek().cloned() else {
                covered.push(covered.at..span.range.end, span.meaning);
                break;
            };

            if range.start > covered.at {
                let end = range.start.min(span.range.end);

                covered.push(covered.at..end, span.meaning);
            } else {
                covered.push(covered.at..range.end, meaning);
                marks.next();
            }
        }
    }

    covered.spans
}

fn unreadable_bytes(line: &[u8]) -> Vec<(Range<usize>, Meaning)> {
    let mut found = Vec::new();
    let mut at = 0;

    for chunk in line.utf8_chunks() {
        let start = at + chunk.valid().len();

        at = start + chunk.invalid().len();
        found.push((start..at, Meaning::Refused));
    }

    found
}
