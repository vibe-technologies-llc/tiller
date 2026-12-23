use std::net::IpAddr;

use serde::{Deserialize, Serialize};

use crate::ConfigError;

const ON_THE_LOCAL_LINK: &str = ".local";
const LONGEST_LABEL: usize = 63;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CloudflareSection {
    pub team: CloudflareTeam,
    pub audience: CloudflareAudience,
    pub host: PublicHost,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct CloudflareTeam(String);

impl CloudflareTeam {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for CloudflareTeam {
    type Error = ConfigError;

    fn try_from(written: String) -> Result<Self, Self::Error> {
        let team = written.trim().to_ascii_lowercase();

        if is_a_label(&team) {
            Ok(Self(team))
        } else {
            Err(ConfigError::CloudflareTeam { team: written })
        }
    }
}

impl From<CloudflareTeam> for String {
    fn from(team: CloudflareTeam) -> Self {
        team.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct CloudflareAudience(String);

impl CloudflareAudience {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for CloudflareAudience {
    type Error = ConfigError;

    fn try_from(written: String) -> Result<Self, Self::Error> {
        let audience = written.trim();

        if !audience.is_empty() && audience.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
            Ok(Self(audience.to_owned()))
        } else {
            Err(ConfigError::CloudflareAudience { audience: written })
        }
    }
}

impl From<CloudflareAudience> for String {
    fn from(audience: CloudflareAudience) -> Self {
        audience.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct PublicHost(String);

impl PublicHost {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn is(&self, host: &str) -> bool {
        self.0.eq_ignore_ascii_case(host)
    }
}

impl TryFrom<String> for PublicHost {
    type Error = ConfigError;

    fn try_from(written: String) -> Result<Self, Self::Error> {
        let host = written.trim().to_ascii_lowercase();

        let is_used_at_home = !host.contains('.')
            || host.ends_with(ON_THE_LOCAL_LINK)
            || host.parse::<IpAddr>().is_ok();

        if !is_used_at_home && host.split('.').all(is_a_label) {
            Ok(Self(host))
        } else {
            Err(ConfigError::PublicHost { host: written })
        }
    }
}

impl From<PublicHost> for String {
    fn from(host: PublicHost) -> Self {
        host.0
    }
}

fn is_a_label(label: &str) -> bool {
    (1..=LONGEST_LABEL).contains(&label.len())
        && label
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::Config;

    const AUDIENCE: &str = "4c1d";

    fn read(section: &str) -> Result<Config, ConfigError> {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("tiller.toml");

        fs::write(&path, section).unwrap();
        Config::load(&path)
    }

    #[test]
    fn three_lines_set_the_door_and_without_them_there_is_none() {
        let written = format!(
            "[cloudflare]\nteam = \"Workshop\"\naudience = \"{AUDIENCE}\"\n\
             host = \"Printer.example.com\"\n"
        );

        let section = read(&written).unwrap().cloudflare.unwrap();

        assert_eq!(section.team.as_str(), "workshop");
        assert_eq!(section.audience.as_str(), AUDIENCE);
        assert_eq!(section.host.as_str(), "printer.example.com");
        assert!(section.host.is("PRINTER.example.com"));
        assert!(!section.host.is("other.example.com"));
        assert_eq!(read("").unwrap().cloudflare, None);
    }

    #[test]
    fn a_door_half_set_up_stops_the_start() {
        let whole = [
            "team = \"workshop\"",
            "audience = \"4c1d\"",
            "host = \"printer.example.com\"",
        ];

        assert!(read(&format!("[cloudflare]\n{}\n", whole.join("\n"))).is_ok());

        for left_out in 0..whole.len() {
            let mut lines = whole.to_vec();

            lines.remove(left_out);

            assert!(
                read(&format!("[cloudflare]\n{}\n", lines.join("\n"))).is_err(),
                "{lines:?}"
            );
        }
    }

    #[test]
    fn a_name_used_at_home_cannot_become_the_door() {
        for host in [
            "localhost",
            "voron",
            "voron.local",
            "192.168.1.7",
            "*.example.com",
            "https://printer.example.com",
            "printer.example.com:443",
            "printer.example.com.",
            "printer..com",
            "",
        ] {
            assert!(PublicHost::try_from(host.to_owned()).is_err(), "{host:?}");
        }
    }

    #[test]
    fn a_team_is_its_name_alone_and_an_audience_is_never_blank() {
        for team in [
            "",
            "workshop.cloudflareaccess.com",
            "https://workshop",
            "a/b",
        ] {
            assert!(
                CloudflareTeam::try_from(team.to_owned()).is_err(),
                "{team:?}"
            );
        }

        for audience in ["", " ", "a b", "\"4c1d\""] {
            assert!(
                CloudflareAudience::try_from(audience.to_owned()).is_err(),
                "{audience:?}"
            );
        }
    }
}
