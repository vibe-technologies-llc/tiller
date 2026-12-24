use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{ConfigError, DeviceUrl, ServiceName};

const LONGEST_NAME: usize = 64;
const TAKEN_NAMES: [&str; 4] = ["full", "moonraker", "system", "tiller"];

pub const KLIPPER: &str = "klipper";

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct UpdatesSection {
    pub system_packages: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tiller_release: Option<ReleaseAddress>,
}

impl Default for UpdatesSection {
    fn default() -> Self {
        Self {
            system_packages: true,
            tiller_release: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct ReleaseAddress(DeviceUrl);

impl ReleaseAddress {
    pub fn url(&self) -> &DeviceUrl {
        &self.0
    }
}

impl TryFrom<String> for ReleaseAddress {
    type Error = ConfigError;

    fn try_from(written: String) -> Result<Self, Self::Error> {
        DeviceUrl::try_from(written)
            .ok()
            .filter(|url| url.is_encrypted)
            .map(Self)
            .ok_or(ConfigError::ReleaseAddress)
    }
}

impl From<ReleaseAddress> for String {
    fn from(address: ReleaseAddress) -> Self {
        address.0.into()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct RepositorySection {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub virtualenv: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub requirements: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub services: Option<Vec<ServiceName>>,
}

impl RepositorySection {
    pub fn refuse_what_cannot_be(&self, name: &str) -> Result<(), ConfigError> {
        let is_unfit = name.trim().is_empty()
            || name.len() > LONGEST_NAME
            || name.contains(char::is_control)
            || TAKEN_NAMES.contains(&name);

        if is_unfit {
            return Err(ConfigError::RepositoryName {
                name: name.to_owned(),
            });
        }

        if self.path.is_none() && name != KLIPPER {
            return Err(ConfigError::RepositoryPathMissing {
                name: name.to_owned(),
            });
        }

        let relative = [self.path.as_ref(), self.virtualenv.as_ref()]
            .into_iter()
            .flatten()
            .find(|path| !path.is_absolute());

        if let Some(path) = relative {
            return Err(ConfigError::RepositoryPathNotWhole { path: path.clone() });
        }

        match &self.requirements {
            Some(file) if !stays_inside(file) => {
                Err(ConfigError::RepositoryRequirements { file: file.clone() })
            }

            _ => Ok(()),
        }
    }
}

fn stays_inside(file: &str) -> bool {
    !file.is_empty()
        && !file.starts_with('-')
        && !file.contains(char::is_control)
        && Path::new(file)
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::Config;

    fn load(written: &str) -> Result<Config, ConfigError> {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("tiller.toml");

        fs::write(&path, written).unwrap();

        Config::load(&path)
    }

    #[test]
    fn nothing_is_asked_about_tiller_itself_until_the_owner_says_where() {
        let unsaid = Config::default().updates;
        let said = load("[updates]\ntiller_release = \"https://example.org/latest\"\n").unwrap();

        assert_eq!(unsaid.tiller_release, None);
        assert_eq!(
            said.updates.tiller_release.unwrap().url().path_and_query(),
            "/latest"
        );
        assert!(load("[updates]\ntiller_release = \"http://example.org/latest\"\n").is_err());
        assert!(load("[updates]\ntiller_release = \"https://a:b@example.org/\"\n").is_err());
    }

    #[test]
    fn a_repository_has_a_whole_path_and_a_name_of_its_own() {
        for (written, is_accepted) in [
            ("[repository.screen]\npath = \"/home/pi/screen\"", true),
            ("[repository.screen]\npath = \"screen\"", false),
            ("[repository.screen]\nservices = [\"screen\"]", false),
            ("[repository.klipper]\nvirtualenv = \"/home/pi/env\"", true),
            ("[repository.system]\npath = \"/home/pi/screen\"", false),
            ("[repository.tiller]\npath = \"/home/pi/screen\"", false),
            ("[repository.\"\"]\npath = \"/home/pi/screen\"", false),
        ] {
            assert_eq!(load(written).is_ok(), is_accepted, "{written}");
        }
    }

    #[test]
    fn the_python_packages_are_listed_by_a_file_inside_the_repository() {
        for (file, is_accepted) in [
            ("scripts/requirements.txt", true),
            ("../requirements.txt", false),
            ("/etc/requirements.txt", false),
            ("--index-url=https://example.org", false),
            ("", false),
        ] {
            let written =
                format!("[repository.screen]\npath = \"/screen\"\nrequirements = \"{file}\"");

            assert_eq!(load(&written).is_ok(), is_accepted, "{file}");
        }
    }
}
