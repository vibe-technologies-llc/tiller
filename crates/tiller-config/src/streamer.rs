use std::{
    fmt::{self, Display, Formatter},
    num::NonZeroU16,
};

use serde::{Deserialize, Serialize};

use crate::ConfigError;

const SIGNS_BESIDE_LETTERS_AND_DIGITS: &str = "-_.";

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct StreamerPath(String);

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(
    deny_unknown_fields,
    expecting = "the port of a streamer on this host, such as `{ port = 8080 }`"
)]
pub struct StreamerSection {
    pub port: NonZeroU16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<StreamerPath>,
}

impl StreamerPath {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn first_name(&self) -> &str {
        self.0.split('/').nth(1).unwrap_or_default()
    }

    pub fn rest_of<'a>(&self, path: &'a str) -> Option<&'a str> {
        path.strip_prefix(self.as_str())
            .filter(|rest| rest.is_empty() || rest.starts_with('/'))
    }
}

impl TryFrom<String> for StreamerPath {
    type Error = ConfigError;

    fn try_from(written: String) -> Result<Self, Self::Error> {
        let fits = |name: &str| {
            !matches!(name, "" | "." | "..")
                && name.chars().all(|sign| {
                    sign.is_ascii_alphanumeric() || SIGNS_BESIDE_LETTERS_AND_DIGITS.contains(sign)
                })
        };

        if written
            .strip_prefix('/')
            .is_some_and(|names| names.split('/').all(fits))
        {
            Ok(Self(written))
        } else {
            Err(ConfigError::StreamerPath { path: written })
        }
    }
}

impl From<StreamerPath> for String {
    fn from(path: StreamerPath) -> Self {
        path.0
    }
}

impl Display for StreamerPath {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::{CamerasSection, Config};

    fn path(written: &str) -> Result<StreamerPath, ConfigError> {
        written.to_owned().try_into()
    }

    fn written(text: &str) -> Result<CamerasSection, ConfigError> {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("tiller.toml");

        fs::write(&path, format!("[cameras.paths]\n{text}\n")).unwrap();

        Config::load(&path).map(|config| config.cameras)
    }

    #[test]
    fn a_path_is_written_in_one_way_only() {
        for fits in ["/webcam", "/webcam2", "/cams/door", "/a.b-c_d"] {
            assert_eq!(path(fits).unwrap().as_str(), fits);
        }

        for refused in [
            "",
            "/",
            "webcam",
            "/webcam/",
            "//webcam",
            "/webcam/..",
            "/./webcam",
            "/web cam",
            "/webcam?action=stream",
            "/%77ebcam",
            "/{webcam}",
            "http://camera.lan",
        ] {
            assert!(path(refused).is_err(), "{refused:?}");
        }
    }

    #[test]
    fn a_path_holds_what_is_below_it_and_not_what_begins_alike() {
        let webcam = path("/webcam").unwrap();

        assert_eq!(webcam.rest_of("/webcam"), Some(""));
        assert_eq!(webcam.rest_of("/webcam/stream"), Some("/stream"));
        assert_eq!(webcam.rest_of("/webcam2/stream"), None);
        assert_eq!(webcam.rest_of("/server/webcam"), None);
    }

    #[test]
    fn a_streamer_is_a_port_of_this_host_and_nothing_elsewhere() {
        let said =
            written("\"/webcam\" = { port = 8080 }\n\"/door\" = { port = 1, path = \"/a\" }")
                .unwrap()
                .paths;

        assert_eq!(said[&path("/webcam").unwrap()].port.get(), 8080);
        assert_eq!(said[&path("/webcam").unwrap()].path, None);
        assert_eq!(said[&path("/door").unwrap()].path, path("/a").ok());

        for (refused, reason) in [
            ("\"/webcam\" = { port = 0 }", "nonzero"),
            ("\"/webcam\" = { port = 70000 }", "70000"),
            ("\"/webcam\" = 8080", "{ port = 8080 }"),
            ("\"/webcam\" = \"http://camera.lan\"", "{ port = 8080 }"),
            ("\"/webcam\" = { path = \"/a\" }", "port"),
            ("\"/webcam\" = { port = 1, host = \"camera.lan\" }", "host"),
            ("\"/webcam\" = { port = 1, path = \"/../b\" }", "/../b"),
            ("webcam = { port = 1 }", "\"webcam\""),
        ] {
            let ConfigError::Parse { source, .. } = written(refused).unwrap_err() else {
                panic!("a parse error was expected");
            };

            assert!(source.message().contains(reason), "{refused}: {source}");
        }
    }
}
