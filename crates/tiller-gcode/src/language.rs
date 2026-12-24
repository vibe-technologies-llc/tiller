pub(crate) mod colouring;
mod configuration;
mod explaining;
mod formatting;
mod line_state;
pub(crate) mod marks;
mod own;
mod phrases;
mod reference;
pub(crate) mod search;
pub(crate) mod syntax;
pub(crate) mod templates;
pub(crate) mod units;

pub use self::{
    colouring::{Meaning, Span},
    configuration::{ConfigLine, ConfigState, ValueKind, without_comment},
    explaining::{Explanation, ParameterHere},
    formatting::{CommentGap, Edit, FormatOptions, Formatter, apply},
    line_state::LineState,
    own::{OwnInstruction, OwnParameter},
    reference::{Absent, Entry, Family, Instruction, Parameter, Reference},
    units::Unit,
};
