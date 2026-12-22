use std::{fmt, str::FromStr};

use tiller_protocol::{DEFAULT_PORT, WEBSOCKET_PATH};

use crate::LinkError;

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct Address {
    host: String,
    port: u16,
}

impl Address {
    pub fn websocket(&self) -> String {
        format!("ws://{self}{WEBSOCKET_PATH}")
    }
}

impl fmt::Display for Address {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}:{}", self.host, self.port)
    }
}

impl FromStr for Address {
    type Err = LinkError;

    fn from_str(text: &str) -> Result<Self, LinkError> {
        let refused = || LinkError::NotAnAddress(text.to_owned());
        let named = text
            .trim()
            .trim_start_matches("http://")
            .trim_end_matches('/');

        let (host, port) = match named.rsplit_once(':') {
            Some((host, port)) if !port.contains(']') => {
                (host, port.parse().map_err(|_| refused())?)
            }

            _ => (named, DEFAULT_PORT),
        };
        let is_ipv6 = host.starts_with('[') && host.ends_with(']');

        let is_written_like_a_host = host.chars().all(|character| {
            character.is_ascii_alphanumeric()
                || matches!(character, '.' | '-' | '_')
                || (is_ipv6 && matches!(character, '[' | ']' | ':'))
        });

        if host.is_empty() || !is_written_like_a_host {
            return Err(refused());
        }

        Ok(Self {
            host: host.to_owned(),
            port,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_people_type_finds_the_socket() {
        let typed = [
            ("voron.local", "ws://voron.local:7125/websocket"),
            ("http://10.0.0.4/", "ws://10.0.0.4:7125/websocket"),
            ("10.0.0.4:7130", "ws://10.0.0.4:7130/websocket"),
            ("[fe80::1]", "ws://[fe80::1]:7125/websocket"),
            ("[fe80::1]:80", "ws://[fe80::1]:80/websocket"),
        ];

        for (text, socket) in typed {
            assert_eq!(text.parse::<Address>().unwrap().websocket(), socket);
        }
    }

    #[test]
    fn what_is_not_a_host_is_refused() {
        for text in ["", "a b", "voron:", "voron:99999", "host/path", "fe80::1"] {
            assert!(text.parse::<Address>().is_err(), "{text:?}");
        }
    }
}
