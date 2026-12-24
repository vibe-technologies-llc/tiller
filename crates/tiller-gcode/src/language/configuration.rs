use std::ops::Range;

use super::templates::{self, Open};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ConfigState {
    depth: Option<usize>,
    kind: ValueKind,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ValueKind {
    #[default]
    Plain,
    Pin,
    Gcode,
    Template,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfigLine<'a> {
    Blank,
    Comment,
    Saved,
    Include(&'a str),
    Section(&'a str),
    Option { name: &'a str, value: &'a str },
    Continued(&'a str),
    Unreadable,
}

impl ConfigState {
    pub fn kind(self) -> ValueKind {
        self.kind
    }

    pub fn read<'a>(&mut self, line: &'a str) -> ConfigLine<'a> {
        if line.starts_with("#*#") {
            return ConfigLine::Saved;
        }

        let spoken = without_hash(line);

        if let Some(spec) = header_of(spoken).and_then(|name| name.strip_prefix("include ")) {
            *self = Self::default();
            return ConfigLine::Include(spec.trim());
        }

        let text = without_semicolon(spoken).trim();

        if text.is_empty() {
            return if spoken.trim().is_empty() {
                ConfigLine::Blank
            } else {
                ConfigLine::Comment
            };
        }

        let depth = line.chars().take_while(|sign| sign.is_whitespace()).count();

        if self.depth.is_some_and(|above| depth > above) {
            return ConfigLine::Continued(text);
        }

        *self = Self::default();

        if let Some(section) = header_of(text) {
            return ConfigLine::Section(section);
        }

        let Some((name, value)) = text.split_once([':', '=']) else {
            return ConfigLine::Unreadable;
        };
        let name = name.trim_end();

        if name.is_empty() {
            return ConfigLine::Unreadable;
        }

        self.depth = Some(depth);
        self.kind = ValueKind::of(name);

        ConfigLine::Option {
            name,
            value: value.trim_start(),
        }
    }
}

impl ValueKind {
    fn of(name: &str) -> Self {
        let name = name.to_ascii_lowercase();

        if name == "gcode" || name.ends_with("_gcode") {
            Self::Gcode
        } else if name == "pin" || name.ends_with("_pin") || name.ends_with("_pins") {
            Self::Pin
        } else if matches!(name.as_str(), "text" | "template" | "content") {
            Self::Template
        } else {
            Self::Plain
        }
    }
}

pub fn without_comment(line: &str) -> &str {
    without_semicolon(without_hash(line))
}

fn without_semicolon(line: &str) -> &str {
    let comment = line.match_indices(';').find(|(at, _)| {
        line[..*at]
            .chars()
            .next_back()
            .is_none_or(char::is_whitespace)
    });

    comment.map_or(line, |(at, _)| &line[..at])
}

fn without_hash(line: &str) -> &str {
    line.split('#').next().unwrap_or_default()
}

fn header_of(line: &str) -> Option<&str> {
    let inside = line.strip_prefix('[')?;
    let name = &inside[..inside.rfind(']')?];

    (!name.is_empty()).then_some(name)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Configuration {
    pub state: ConfigState,
    pub open: Option<Open>,
}

pub(super) struct Read<'a> {
    pub part: ConfigLine<'a>,
    pub text: Range<usize>,
    pub comment: usize,
    pub value: Range<usize>,
    pub open: Option<Open>,
    pub after: Configuration,
}

impl Configuration {
    pub fn read(mut self, line: &str) -> Read<'_> {
        let part = self.state.read(line);
        let spoken = without_comment(line);
        let end = spoken.trim_end().len();

        let start = end - spoken.trim().len();
        let value = match part {
            ConfigLine::Option { value, .. } | ConfigLine::Continued(value) => {
                end - value.len()..end
            }

            _ => end..end,
        };

        if !matches!(
            part,
            ConfigLine::Continued(_) | ConfigLine::Blank | ConfigLine::Comment | ConfigLine::Saved
        ) {
            self.open = None;
        }

        let open = self.open;

        if !value.is_empty() && matches!(self.state.kind, ValueKind::Gcode | ValueKind::Template) {
            self.open = templates::scan(line[value.clone()].as_bytes(), open).open;
        }

        Read {
            part,
            text: start..end,
            comment: spoken.len(),
            value,
            open,
            after: self,
        }
    }
}
