use std::ops::Range;

use tiller_gcode::language::{Family, Meaning, Span};
use tiller_theme::Token;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum CodeInk {
    Plain,
    Movement,
    Extrusion,
    Heating,
    Cooling,
    Macros,
    Numbers,
    Texts,
    Marks,
    Templates,
    Quiet,
    Refused,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InkSpan {
    pub range: Range<usize>,
    pub ink: CodeInk,
}

impl CodeInk {
    pub const ALL: [Self; 12] = [
        Self::Plain,
        Self::Movement,
        Self::Extrusion,
        Self::Heating,
        Self::Cooling,
        Self::Macros,
        Self::Numbers,
        Self::Texts,
        Self::Marks,
        Self::Templates,
        Self::Quiet,
        Self::Refused,
    ];

    pub const SAMPLES: [&[(Self, &str)]; 9] = [
        &[
            (Self::Movement, "G1 "),
            (Self::Plain, "X"),
            (Self::Numbers, "20"),
        ],
        &[(Self::Extrusion, "M83")],
        &[
            (Self::Heating, "M104 "),
            (Self::Plain, "S"),
            (Self::Numbers, "215"),
        ],
        &[
            (Self::Cooling, "M106 "),
            (Self::Plain, "S"),
            (Self::Numbers, "128"),
        ],
        &[(Self::Macros, "LOAD_FILAMENT")],
        &[(Self::Plain, "M117 "), (Self::Texts, "Hello")],
        &[(Self::Marks, ";TYPE:Infill")],
        &[(Self::Templates, "{% endif %}")],
        &[(Self::Quiet, "; a note")],
    ];

    pub fn of(meaning: Meaning) -> Self {
        match meaning {
            Meaning::Instruction(family) => Self::of_a_family(family),
            Meaning::Blank | Meaning::Parameter => Self::Plain,
            Meaning::Section => Self::Macros,
            Meaning::OptionName => Self::Movement,
            Meaning::Pin => Self::Extrusion,
            Meaning::Number => Self::Numbers,
            Meaning::Text => Self::Texts,
            Meaning::Autosave | Meaning::Feature | Meaning::Layer | Meaning::Object => Self::Marks,
            Meaning::Template => Self::Templates,
            Meaning::Refused => Self::Refused,

            Meaning::Equals
            | Meaning::LineNumber
            | Meaning::Checksum
            | Meaning::Comment
            | Meaning::Picture
            | Meaning::Setting => Self::Quiet,
        }
    }

    pub fn of_a_family(family: Family) -> Self {
        match family {
            Family::Movement => Self::Movement,
            Family::Heating => Self::Heating,
            Family::Fans => Self::Cooling,
            Family::Extrusion => Self::Extrusion,
            Family::Macro => Self::Macros,
            Family::Other => Self::Plain,
            Family::Foreign => Self::Quiet,
        }
    }

    pub fn token(self) -> Token {
        match self {
            Self::Plain => Token::Text,
            Self::Movement => Token::Movement,
            Self::Extrusion => Token::Extrusion,
            Self::Heating => Token::Heat,
            Self::Cooling => Token::Cool,
            Self::Macros => Token::Macros,
            Self::Numbers => Token::Numbers,
            Self::Texts => Token::Texts,
            Self::Marks => Token::Marks,
            Self::Templates => Token::Templates,
            Self::Quiet => Token::Muted,
            Self::Refused => Token::Danger,
        }
    }

    pub fn css_variable(self) -> &'static str {
        match self {
            Self::Plain => "--text",
            Self::Movement => "--movement",
            Self::Extrusion => "--extrusion",
            Self::Heating => "--heat",
            Self::Cooling => "--cool",
            Self::Macros => "--macros",
            Self::Numbers => "--numbers",
            Self::Texts => "--texts",
            Self::Marks => "--marks",
            Self::Templates => "--templates",
            Self::Quiet => "--muted",
            Self::Refused => "--danger",
        }
    }
}

pub(super) fn inked(spans: Vec<Span>) -> Vec<InkSpan> {
    let mut inked: Vec<InkSpan> = Vec::with_capacity(spans.len());

    for span in spans {
        let ink = CodeInk::of(span.meaning);

        match inked.last_mut() {
            Some(last) if span.meaning == Meaning::Blank || last.ink == ink => {
                last.range.end = span.range.end;
            }

            _ => inked.push(InkSpan {
                range: span.range,
                ink,
            }),
        }
    }

    inked
}
