use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
};

use toml::{Table, Value};

use crate::{Config, ConfigError, Overrides};

pub type WrittenSections = BTreeMap<String, BTreeMap<String, String>>;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ConfigFile {
    pub config: Config,
    pub path: Option<PathBuf>,
    pub written: WrittenSections,
    pub overrides: Overrides,
}

impl ConfigFile {
    pub fn load_under(path: &Path, overrides: Overrides) -> Result<Self, ConfigError> {
        let mut file = Self::load(path)?;

        overrides.clone().apply_to(&mut file.config);

        Ok(Self { overrides, ..file })
    }

    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,

            Err(source) if source.kind() == io::ErrorKind::NotFound => {
                return Ok(Self {
                    path: Some(path.to_owned()),
                    ..Self::default()
                });
            }

            Err(source) => {
                return Err(ConfigError::Read {
                    path: path.to_owned(),
                    source,
                });
            }
        };

        let unparsed = |source| ConfigError::Parse {
            path: path.to_owned(),
            source,
        };

        let config: Config = toml::from_str(&text).map_err(unparsed)?;

        config.purge.refuse_what_the_macro_refuses()?;

        Ok(Self {
            config,
            path: Some(path.to_owned()),
            written: as_written(toml::from_str(&text).map_err(unparsed)?),
            overrides: Overrides::default(),
        })
    }
}

impl From<Config> for ConfigFile {
    fn from(config: Config) -> Self {
        Self {
            config,
            ..Self::default()
        }
    }
}

fn as_written(sections: Table) -> WrittenSections {
    sections
        .into_iter()
        .filter_map(|(section, options)| match options {
            Value::Table(options) => Some((
                section,
                options
                    .into_iter()
                    .map(|(option, value)| (option, in_words(value)))
                    .collect(),
            )),

            _ => None,
        })
        .collect()
}

fn in_words(value: Value) -> String {
    match value {
        Value::String(text) => text,
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_written_is_kept_apart_from_the_defaults() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("tiller.toml");

        fs::write(&path, "[server]\nport = 7200\naddress = \"::1\"\n").unwrap();

        let file = ConfigFile::load(&path).unwrap();

        assert_eq!(file.config.server.port, 7200);
        assert_eq!(
            file.written,
            BTreeMap::from([(
                "server".to_owned(),
                BTreeMap::from([
                    ("address".to_owned(), "::1".to_owned()),
                    ("port".to_owned(), "7200".to_owned())
                ])
            )])
        );
    }
}
