use std::{
    fmt::{self, Debug, Display, Formatter},
    time::Duration,
};

use serde::{Deserialize, Serialize};

use crate::{ConfigError, DeviceUrl};

const SCHEME: &str = "://";
const USUAL_SCHEME: &str = "http://";
const USUAL_RATE: Duration = Duration::from_secs(5);
const LEAST_RATE: f64 = 0.1;
const MOST_RATE: f64 = 3600.0;

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SpoolmanSection {
    pub server: SpoolmanUrl,
    #[serde(default)]
    pub sync_rate: SyncRate,
}

#[derive(Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct SpoolmanUrl(DeviceUrl);

impl SpoolmanUrl {
    pub fn is_encrypted(&self) -> bool {
        self.0.is_encrypted
    }

    pub fn host(&self) -> &str {
        &self.0.host
    }

    pub fn port(&self) -> u16 {
        self.0.port
    }

    pub fn base(&self) -> &str {
        self.0.path_and_query().trim_end_matches('/')
    }
}

impl TryFrom<String> for SpoolmanUrl {
    type Error = ConfigError;

    fn try_from(written: String) -> Result<Self, Self::Error> {
        let written = written.trim();
        let whole = if written.contains(SCHEME) {
            written.to_owned()
        } else {
            format!("{USUAL_SCHEME}{written}")
        };

        DeviceUrl::try_from(whole)
            .ok()
            .filter(|url| leads_only_downwards(url.path_and_query()))
            .map(Self)
            .ok_or(ConfigError::SpoolmanUrl)
    }
}

fn leads_only_downwards(path: &str) -> bool {
    !path.contains(['?', '%']) && !path.split('/').any(|part| matches!(part, "." | ".."))
}

impl From<SpoolmanUrl> for String {
    fn from(url: SpoolmanUrl) -> Self {
        url.to_string()
    }
}

impl Display for SpoolmanUrl {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}{}", self.0, self.base())
    }
}

impl Debug for SpoolmanUrl {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "SpoolmanUrl({self})")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "f64", into = "f64")]
pub struct SyncRate(Duration);

impl SyncRate {
    pub fn get(self) -> Duration {
        self.0
    }
}

impl Default for SyncRate {
    fn default() -> Self {
        Self(USUAL_RATE)
    }
}

impl TryFrom<f64> for SyncRate {
    type Error = ConfigError;

    fn try_from(seconds: f64) -> Result<Self, Self::Error> {
        if (LEAST_RATE..=MOST_RATE).contains(&seconds) {
            Ok(Self(Duration::from_secs_f64(seconds)))
        } else {
            Err(ConfigError::SpoolmanSyncRate {
                seconds,
                least: LEAST_RATE,
                most: MOST_RATE,
            })
        }
    }
}

impl From<SyncRate> for f64 {
    fn from(rate: SyncRate) -> Self {
        rate.0.as_secs_f64()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn section(written: &str) -> Result<SpoolmanSection, toml::de::Error> {
        toml::from_str(written)
    }

    #[test]
    fn a_server_is_written_as_for_moonraker() {
        for (written, shown, base) in [
            ("http://192.168.0.123:7912", "http://192.168.0.123:7912", ""),
            ("192.168.0.123:7912/", "http://192.168.0.123:7912", ""),
            (
                "https://home.lan/spools/",
                "https://home.lan:443/spools",
                "/spools",
            ),
        ] {
            let read = section(&format!("server = \"{written}\"")).unwrap();

            assert_eq!(read.server.to_string(), shown);
            assert_eq!(read.server.base(), base);
            assert_eq!(read.sync_rate.get(), Duration::from_secs(5));
        }
    }

    #[test]
    fn what_is_no_address_of_a_server_is_refused_without_repeating_it() {
        for written in [
            "",
            "ftp://spools.lan",
            "http://pi:hunter2@spools.lan",
            "http://spools.lan/?token=hunter2",
            "http://spools.lan/a/../b",
            "http://spools.lan/%2e%2e/b",
        ] {
            let refused = SpoolmanUrl::try_from(written.to_owned()).unwrap_err();

            assert!(!refused.to_string().contains("hunter2"), "{written}");
        }

        assert!(section("sync_rate = 5").is_err());
    }

    #[test]
    fn the_rate_is_a_number_of_seconds_within_bounds() {
        let rate = |written: &str| {
            section(&format!("server = \"spools.lan\"\nsync_rate = {written}"))
                .map(|section| section.sync_rate.get())
        };

        assert_eq!(rate("30").unwrap(), Duration::from_secs(30));
        assert_eq!(rate("0.5").unwrap(), Duration::from_millis(500));

        for refused in ["0", "-1", "nan", "3601"] {
            assert!(rate(refused).is_err(), "{refused}");
        }
    }
}
