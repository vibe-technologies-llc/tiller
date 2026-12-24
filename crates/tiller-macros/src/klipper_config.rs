mod folder;
mod lines;
mod pattern;
mod section;
mod text;
mod whole;

pub use self::{
    folder::ConfigFolder,
    lines::{Line, lines_of},
    section::{LoadedConfig, Section},
    text::{ConfigText, Item, without_comment},
    whole::WholeConfig,
};
