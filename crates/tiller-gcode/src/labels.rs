use std::{
    fmt::Write as _,
    io::{self, Read, Seek},
};

use crate::{
    Bounds, GcodeError,
    lines::{Content, Line, Lines},
    motion::{Command, Motion},
    object_marks::ObjectMarks,
    object_names::ObjectNames,
    outline::Outline,
};

const EXCLUDE_OBJECT: &[u8] = b"EXCLUDE_OBJECT";
const CANCEL_OBJECT: (u8, u32) = (b'M', 486);
const MOST_LABELLED: usize = 512;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObjectLabels {
    definitions: Vec<String>,
    names: Vec<Option<String>>,
    last_ends_at: Option<u64>,
}

impl ObjectLabels {
    pub fn missing_from(gcode: impl Read + Seek) -> Result<Option<Self>, GcodeError> {
        let mut lines = Lines::open(gcode)?;
        let mut marks = ObjectMarks::default();
        let mut motion = Motion::default();
        let mut outlines = Vec::new();
        let mut last_stroke_end = 0;

        while let Some(line) = lines.next()? {
            let code = match line.content() {
                Some(Content::Code(code)) => code,

                Some(Content::Comment(comment)) => {
                    marks.read(&comment);

                    if marks.names().len() > MOST_LABELLED {
                        return Ok(None);
                    }

                    continue;
                }

                None => continue,
            };

            let command = Command::parse(code);

            if is_a_label(code, command.as_ref()) {
                return Ok(None);
            }

            let stroke = command
                .filter(|_| line.has_a_newline())
                .and_then(|command| motion.apply(&command));

            if let Some((stroke, object)) = stroke.zip(marks.current()) {
                outlines.resize_with(marks.names().len(), Outline::default);
                outlines[object].draw(&stroke);
                last_stroke_end = line.offset + line.length;
            }
        }

        outlines.resize_with(marks.names().len(), Outline::default);

        Ok(Self::of(
            marks.names(),
            &outlines,
            marks.current().map(|_| last_stroke_end),
        ))
    }

    fn of(labels: &[String], outlines: &[Outline], last_ends_at: Option<u64>) -> Option<Self> {
        let mut free = ObjectNames::default();

        let names = labels
            .iter()
            .zip(outlines)
            .map(|(label, outline)| (!outline.is_empty()).then(|| free.name_for(label)))
            .collect::<Vec<_>>();
        let definitions = names
            .iter()
            .zip(outlines)
            .filter_map(|(name, outline)| definition(name.as_ref()?, &outline.corners()))
            .collect::<Vec<_>>();

        (!definitions.is_empty()).then_some(Self {
            definitions,
            names,
            last_ends_at,
        })
    }

    pub fn added_to<R: Read + Seek>(self, gcode: R) -> Result<LabelledGcode<R>, GcodeError> {
        Ok(LabelledGcode {
            lines: Lines::open(gcode)?,
            labeller: Labeller {
                labels: self,
                marks: ObjectMarks::default(),
                started: None,
                are_defined: false,
                newline: None,
            },
            ready: Vec::new(),
            given: 0,
        })
    }
}

fn is_a_label(code: &[u8], command: Option<&Command>) -> bool {
    code.get(..EXCLUDE_OBJECT.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(EXCLUDE_OBJECT))
        || command.is_some_and(|command| (command.letter, command.number) == CANCEL_OBJECT)
}

fn definition(name: &str, corners: &[[f64; 2]]) -> Option<String> {
    let Bounds { minimum, maximum } = Bounds::around(corners.iter().copied())?;

    let centre = |axis: usize| f64::midpoint(minimum[axis], maximum[axis]);
    let polygon = corners
        .iter()
        .map(|[x, y]| format!("[{x},{y}]"))
        .collect::<Vec<_>>()
        .join(",");

    let mut definition = format!("EXCLUDE_OBJECT_DEFINE NAME={name}");

    let _ = write!(
        definition,
        " CENTER={:.3},{:.3} POLYGON=[{polygon}]",
        centre(0),
        centre(1)
    );

    Some(definition)
}

#[derive(Debug)]
struct Labeller {
    labels: ObjectLabels,
    marks: ObjectMarks,
    started: Option<usize>,
    are_defined: bool,
    newline: Option<&'static str>,
}

impl Labeller {
    fn write_before(&mut self, line: &Line, written: &mut Vec<u8>) {
        let is_past_the_last = self
            .labels
            .last_ends_at
            .is_some_and(|end| line.offset >= end);

        if self.newline.is_none() {
            self.newline = Some(if line.raw.ends_with(b"\r\n") {
                "\r\n"
            } else {
                "\n"
            });
        }

        if is_past_the_last {
            self.enter(None, written);
        }

        match line.content() {
            Some(Content::Comment(comment)) => {
                self.marks.read(&comment);

                if self.marks.current().is_none() {
                    self.enter(None, written);
                }
            }

            Some(Content::Code(code)) => {
                if !self.are_defined {
                    self.define(written);
                }

                let object = self
                    .marks
                    .current()
                    .filter(|_| !is_past_the_last && !is_a_tool_change(code))
                    .filter(|object| self.labels.names[*object].is_some());

                self.enter(object, written);
            }

            None => {}
        }
    }

    fn define(&mut self, written: &mut Vec<u8>) {
        for definition in std::mem::take(&mut self.labels.definitions) {
            self.write(&definition, written);
        }

        self.are_defined = true;
    }

    fn enter(&mut self, object: Option<usize>, written: &mut Vec<u8>) {
        if self.started == object {
            return;
        }

        let name_of = |object: usize| self.labels.names[object].as_deref();
        let ended = self.started.and_then(name_of);
        let started = object.and_then(name_of);

        if let Some(name) = ended {
            self.write(&format!("EXCLUDE_OBJECT_END NAME={name}"), written);
        }

        if let Some(name) = started {
            self.write(&format!("EXCLUDE_OBJECT_START NAME={name}"), written);
        }

        self.started = object;
    }

    fn write(&self, command: &str, written: &mut Vec<u8>) {
        written.extend_from_slice(command.as_bytes());
        written.extend_from_slice(self.newline.unwrap_or("\n").as_bytes());
    }
}

fn is_a_tool_change(code: &[u8]) -> bool {
    Command::parse(code).is_some_and(|command| command.letter == b'T')
}

#[derive(Debug)]
pub struct LabelledGcode<R> {
    lines: Lines<R>,
    labeller: Labeller,
    ready: Vec<u8>,
    given: usize,
}

impl<R: Read + Seek> LabelledGcode<R> {
    fn make_ready(&mut self) -> io::Result<()> {
        self.ready.clear();
        self.given = 0;

        match self.lines.next()? {
            Some(line) => {
                self.labeller.write_before(&line, &mut self.ready);
                self.ready.extend_from_slice(line.raw);
            }

            None => self.labeller.enter(None, &mut self.ready),
        }

        Ok(())
    }
}

impl<R: Read + Seek> Read for LabelledGcode<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let mut filled = 0;

        while filled < buffer.len() {
            if self.given == self.ready.len() {
                self.make_ready()?;

                if self.ready.is_empty() {
                    break;
                }
            }

            let count = (self.ready.len() - self.given).min(buffer.len() - filled);

            buffer[filled..filled + count]
                .copy_from_slice(&self.ready[self.given..self.given + count]);
            self.given += count;
            filled += count;
        }

        Ok(filled)
    }
}
