mod folder;
mod lines;
mod pattern;
mod section;
mod text;
mod whole;

pub use self::{
    folder::ConfigFolder,
    lines::{Line, lines_of},
    pattern::{is_magic, is_matched},
    section::{LoadedConfig, Section},
    text::{ConfigText, Item, without_comment},
    whole::WholeConfig,
};
