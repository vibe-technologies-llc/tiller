use std::{
    fmt::{self, Debug, Display, Formatter},
    net::{IpAddr, Ipv6Addr},
    num::NonZeroU16,
};

use serde::{Deserialize, Serialize};

use crate::ConfigError;

const HTTP: &str = "http://";
const HTTPS: &str = "https://";
const USUAL_HTTP_PORT: u16 = 80;
const USUAL_HTTPS_PORT: u16 = 443;
const LONGEST: usize = 2048;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct DeviceAddress {
    pub host: String,
    pub port: Option<NonZeroU16>,
}

impl DeviceAddress {
    fn read(written: &str) -> Option<Self> {
        if let Ok(address) = written.parse::<IpAddr>() {
            return Some(Self {
                host: address.to_string(),
                port: None,
            });
        }

        let (host, rest) = if let Some(bracketed) = written.strip_prefix('[') {
            let (host, rest) = bracketed.split_once(']')?;

            host.parse::<Ipv6Addr>().ok()?;

            (host, rest)
        } else {
            let (host, rest) = written.split_at(written.find(':').unwrap_or(written.len()));

            (Some(host).filter(|host| is_a_name(host))?, rest)
        };

        let port = match rest.strip_prefix(':') {
            Some(port) => Some(port.parse().ok()?),
            None if rest.is_empty() => None,
            None => return None,
        };

        Some(Self {
            host: host.to_ascii_lowercase(),
            port,
        })
    }
}

impl TryFrom<String> for DeviceAddress {
    type Error = ConfigError;

    fn try_from(written: String) -> Result<Self, Self::Error> {
        Self::read(written.trim()).ok_or(ConfigError::PowerAddress)
    }
}

impl From<DeviceAddress> for String {
    fn from(address: DeviceAddress) -> Self {
        address.to_string()
    }
}

impl Display for DeviceAddress {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match (self.host.contains(':'), self.port) {
            (true, Some(port)) => write!(formatter, "[{}]:{port}", self.host),
            (false, Some(port)) => write!(formatter, "{}:{port}", self.host),
            (_, None) => formatter.write_str(&self.host),
        }
    }
}

#[derive(Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct DeviceUrl {
    pub is_encrypted: bool,
    pub host: String,
    pub port: u16,
    path_and_query: String,
}

impl DeviceUrl {
    pub fn path_and_query(&self) -> &str {
        &self.path_and_query
    }

    fn read(written: &str) -> Option<Self> {
        let is_plain = |sign: char| sign.is_ascii_graphic() && !"#\"<>\\^`{|}".contains(sign);

        if written.len() > LONGEST || !written.chars().all(is_plain) {
            return None;
        }

        let (is_encrypted, rest) = match written.strip_prefix(HTTPS) {
            Some(rest) => (true, rest),
            None => (false, written.strip_prefix(HTTP)?),
        };

        let ends_at = rest.find(['/', '?']).unwrap_or(rest.len());
        let (authority, path) = rest.split_at(ends_at);
        let DeviceAddress { host, port } = DeviceAddress::read(authority)?;
        let usual = if is_encrypted {
            USUAL_HTTPS_PORT
        } else {
            USUAL_HTTP_PORT
        };

        Some(Self {
            is_encrypted,
            host,
            port: port.map_or(usual, NonZeroU16::get),
            path_and_query: if path.starts_with('/') {
                path.to_owned()
            } else {
                format!("/{path}")
            },
        })
    }
}

impl TryFrom<String> for DeviceUrl {
    type Error = ConfigError;

    fn try_from(written: String) -> Result<Self, Self::Error> {
        Self::read(written.trim()).ok_or(ConfigError::PowerUrl)
    }
}

impl From<DeviceUrl> for String {
    fn from(url: DeviceUrl) -> Self {
        url.to_string()
    }
}

impl Display for DeviceUrl {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let scheme = if self.is_encrypted { HTTPS } else { HTTP };
        let origin = DeviceAddress {
            host: self.host.clone(),
            port: NonZeroU16::new(self.port),
        };

        write!(formatter, "{scheme}{origin}")
    }
}

impl Debug for DeviceUrl {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "DeviceUrl({self})")
    }
}

fn is_a_name(host: &str) -> bool {
    !host.is_empty()
        && host
            .chars()
            .all(|sign| sign.is_ascii_alphanumeric() || "-_.".contains(sign))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn address(written: &str) -> Result<DeviceAddress, ConfigError> {
        written.to_owned().try_into()
    }

    fn url(written: &str) -> Result<DeviceUrl, ConfigError> {
        written.to_owned().try_into()
    }

    #[test]
    fn a_device_is_named_by_its_host_and_perhaps_a_port() {
        for (written, host, port) in [
            ("192.168.1.124", "192.168.1.124", None),
            ("Plug.lan:8080", "plug.lan", NonZeroU16::new(8080)),
            ("fd00::9", "fd00::9", None),
            ("[fd00::9]:81", "fd00::9", NonZeroU16::new(81)),
        ] {
            let read = address(written).unwrap();

            assert_eq!((read.host.as_str(), read.port), (host, port), "{written}");
        }
    }

    #[test]
    fn a_login_in_an_address_is_refused_without_repeating_it() {
        for written in [
            "",
            "http://plug.lan",
            "plug.lan/cm",
            "pi:hunter2@plug.lan",
            "plug.lan:0",
            "plug lan",
        ] {
            let refused = address(written).unwrap_err().to_string();

            assert!(!refused.contains("hunter2"), "{written}");
        }

        for written in [
            "plug.lan/on",
            "ftp://plug.lan/on",
            "http://pi:hunter2@plug.lan/on",
            "http://plug.lan/a b",
            "http://plug.lan/a#b",
            "http:///on",
        ] {
            let refused = url(written).unwrap_err().to_string();

            assert!(!refused.contains("hunter2"), "{written}");
        }
    }

    #[test]
    fn what_an_address_asks_for_is_kept_and_never_shown() {
        let read = url("http://plug.lan:81/cm?password=hunter2&cmnd=Power").unwrap();
        let bare = url("https://plug.lan?on").unwrap();

        assert_eq!(read.path_and_query(), "/cm?password=hunter2&cmnd=Power");
        assert_eq!(format!("{read} {read:?}").matches("hunter2").count(), 0);
        assert_eq!(String::from(read), "http://plug.lan:81");
        assert_eq!((bare.path_and_query(), bare.port), ("/?on", 443));
    }
}
