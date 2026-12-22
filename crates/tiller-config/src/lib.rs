mod config;
mod error;

pub use self::{
    config::{Config, FilesSection, KlippySection, PurgeSection, PurgeStyle, ServerSection},
    error::ConfigError,
};
