use std::{
    fmt::{self, Write as _},
    net::{IpAddr, Ipv6Addr, SocketAddr},
    str::FromStr,
};

use tiller_protocol::{DEFAULT_PORT, WEBSOCKET_PATH};

use crate::LinkError;

const HTTP_PORT: u16 = 80;
const HTTPS_PORT: u16 = 443;
const THIS_COMPUTER: &str = "localhost";

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct Address {
    is_secure: bool,
    host: String,
    port: u16,
    prefix: String,
}

impl Address {
    pub fn websocket(&self) -> String {
        self.socket_at(WEBSOCKET_PATH)
    }

    pub(crate) fn socket_at(&self, path: &str) -> String {
        let scheme = if self.is_secure { "wss" } else { "ws" };

        format!(
            "{scheme}://{}:{}{}{path}",
            self.host, self.port, self.prefix
        )
    }

    pub fn of_a_camera(url: &str) -> Result<(Self, String), LinkError> {
        let whole = url.split_once('#').map_or(url, |(before, _)| before);
        let (scheme, rest) = whole.split_once("://").unwrap_or_default();

        let written = format!("{}://{}", scheme.to_ascii_lowercase(), in_ascii(rest));

        Self::split_off(&written).ok_or_else(|| LinkError::UnfitCameraAddress {
            host: rest
                .split(['/', '?'])
                .next()
                .and_then(|authority| authority.rsplit('@').next())
                .unwrap_or_default()
                .to_owned(),
        })
    }

    pub fn is_secure(&self) -> bool {
        self.is_secure
    }

    pub(crate) fn is_the_same_server(&self, other: &Self) -> bool {
        self.is_secure == other.is_secure
            && self.host.eq_ignore_ascii_case(&other.host)
            && self.port == other.port
    }

    pub fn is_same_origin_as(&self, url: &str) -> bool {
        let whole = url.split_once('#').map_or(url, |(before, _)| before);
        let Some((scheme, rest)) = whole.split_once("://") else {
            return false;
        };
        let normalised = format!("{}://{rest}", scheme.to_ascii_lowercase());

        Self::split_off(&normalised).is_some_and(|(target, _)| self.is_the_same_server(&target))
    }

    pub fn is_protected_on_the_way(&self) -> bool {
        self.is_secure || self.is_on_this_computer()
    }

    pub fn is_on_this_computer(&self) -> bool {
        is_this_computer(self.host())
    }

    pub fn origin(&self) -> String {
        let (scheme, usual_port) = if self.is_secure {
            ("https", HTTPS_PORT)
        } else {
            ("http", HTTP_PORT)
        };

        if self.port == usual_port {
            format!("{scheme}://{}", self.host)
        } else {
            format!("{scheme}://{}:{}", self.host, self.port)
        }
    }

    pub fn url_of(&self, path: &str) -> String {
        format!("{}{}{path}", self.origin(), self.prefix)
    }

    pub(crate) fn split_off(url: &str) -> Option<(Self, String)> {
        let (scheme, named) = url.split_once("://")?;
        let is_secure = match scheme {
            "https" => true,
            "http" => false,
            _ => return None,
        };

        let start = named.find(['/', '?']).unwrap_or(named.len());
        let (authority, rest) = named.split_at(start);
        let usual_port = if is_secure { HTTPS_PORT } else { HTTP_PORT };
        let with_a_port = match authority.rsplit_once(':') {
            Some((_, port)) if !port.contains(']') => authority.to_owned(),
            _ => format!("{authority}:{usual_port}"),
        };

        let address = read(&format!("{scheme}://{with_a_port}"))?;
        let path = if rest.starts_with('/') {
            rest.to_owned()
        } else {
            format!("/{rest}")
        };

        path.bytes()
            .all(|byte| byte.is_ascii_graphic())
            .then_some((address, path))
    }

    pub fn host(&self) -> &str {
        self.host
            .strip_prefix('[')
            .and_then(|host| host.strip_suffix(']'))
            .unwrap_or(&self.host)
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn plain_socket(&self) -> Option<SocketAddr> {
        if self.is_secure || !self.prefix.is_empty() {
            return None;
        }

        let host = self.host().parse().ok()?;

        Some(SocketAddr::new(host, self.port))
    }

    pub(crate) fn authority(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }

    pub(crate) fn prefix(&self) -> &str {
        &self.prefix
    }
}

impl fmt::Display for Address {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_secure {
            formatter.write_str("https://")?;
        } else if !self.prefix.is_empty() {
            formatter.write_str("http://")?;
        }

        write!(formatter, "{}:{}{}", self.host, self.port, self.prefix)
    }
}

impl FromStr for Address {
    type Err = LinkError;

    fn from_str(text: &str) -> Result<Self, LinkError> {
        read(text.trim()).ok_or_else(|| LinkError::NotAnAddress(text.to_owned()))
    }
}

fn read(text: &str) -> Option<Address> {
    let (scheme, named) = match text.split_once("://") {
        Some((scheme, named)) => (Some(scheme.to_ascii_lowercase()), named),
        None => (None, text),
    };
    let is_secure = match scheme.as_deref() {
        None | Some("http" | "ws") => false,
        Some("https" | "wss") => true,
        Some(_) => return None,
    };

    let (authority, path) = named
        .find('/')
        .map_or((named, ""), |start| named.split_at(start));
    let path = path.trim_end_matches('/');
    let prefix = path.strip_suffix(WEBSOCKET_PATH).unwrap_or(path);

    if !is_a_path(prefix) || (scheme.is_none() && !prefix.is_empty()) {
        return None;
    }

    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) if !port.contains(']') => (host, read_port(port)?),
        _ if is_secure => (authority, HTTPS_PORT),
        _ if !prefix.is_empty() => (authority, HTTP_PORT),
        _ => (authority, DEFAULT_PORT),
    };

    is_a_host(host).then(|| Address {
        is_secure,
        host: host.to_owned(),
        port,
        prefix: prefix.to_owned(),
    })
}

fn in_ascii(text: &str) -> String {
    text.bytes().fold(String::new(), |mut written, byte| {
        if byte.is_ascii_graphic() {
            written.push(byte.into());
        } else {
            let _a_string_takes_everything = write!(written, "%{byte:02X}");
        }

        written
    })
}

fn read_port(text: &str) -> Option<u16> {
    let is_digits = text.bytes().all(|byte| byte.is_ascii_digit());

    text.parse().ok().filter(|port| is_digits && *port != 0)
}

fn is_this_computer(host: &str) -> bool {
    host.eq_ignore_ascii_case(THIS_COMPUTER)
        || host
            .parse::<IpAddr>()
            .is_ok_and(|address| address.is_loopback())
}

fn is_a_host(host: &str) -> bool {
    if let Some(inside) = host.strip_prefix('[') {
        return inside
            .strip_suffix(']')
            .is_some_and(|address| address.parse::<Ipv6Addr>().is_ok());
    }

    !host.is_empty()
        && host
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b".-_".contains(&byte))
}

fn is_a_path(path: &str) -> bool {
    path.bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || b"/-._~%!$&'()*+,;=:@".contains(&byte))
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
            (
                "ws://voron.local:7125/websocket",
                "ws://voron.local:7125/websocket",
            ),
        ];

        for (text, socket) in typed {
            assert_eq!(text.parse::<Address>().unwrap().websocket(), socket);
        }
    }

    #[test]
    fn a_printer_behind_a_proxy_keeps_its_scheme_and_path() {
        let typed = [
            (
                "https://prints.example",
                "wss://prints.example:443/websocket",
            ),
            (
                "HTTPS://prints.example:8443/voron/",
                "wss://prints.example:8443/voron/websocket",
            ),
            (
                "wss://prints.example/voron/websocket",
                "wss://prints.example:443/voron/websocket",
            ),
            (
                "http://prints.example/farm/voron",
                "ws://prints.example:80/farm/voron/websocket",
            ),
        ];

        for (text, socket) in typed {
            assert_eq!(text.parse::<Address>().unwrap().websocket(), socket);
        }
    }

    #[test]
    fn a_path_at_the_printer_becomes_a_whole_url() {
        let typed = [
            (
                "voron.local",
                "http://voron.local:7125/server/files/a.png?modified=1",
            ),
            (
                "https://prints.example/voron",
                "https://prints.example/voron/server/files/a.png?modified=1",
            ),
            (
                "[fe80::1]:80",
                "http://[fe80::1]/server/files/a.png?modified=1",
            ),
        ];

        for (text, url) in typed {
            let address: Address = text.parse().unwrap();

            assert_eq!(address.url_of("/server/files/a.png?modified=1"), url);
        }
    }

    #[test]
    fn an_address_reads_back_as_it_is_shown() {
        for text in [
            "voron.local",
            "[fe80::1]:80",
            "https://prints.example",
            "https://prints.example:7125/voron",
            "http://prints.example/voron",
        ] {
            let address: Address = text.parse().unwrap();

            assert_eq!(address.to_string().parse::<Address>().unwrap(), address);
        }
    }

    #[test]
    fn only_encryption_or_staying_on_this_computer_protects_what_is_sent() {
        let is_protected = |text: &str| text.parse::<Address>().unwrap().is_protected_on_the_way();

        for text in [
            "https://prints.example",
            "LocalHost",
            "127.0.0.9:80",
            "[::1]",
        ] {
            assert!(is_protected(text), "{text}");
        }

        for text in [
            "voron.local",
            "192.168.1.20",
            "localhost.example",
            "[fe80::1]",
        ] {
            assert!(!is_protected(text), "{text}");
        }
    }

    #[test]
    fn an_address_on_a_page_is_taken_apart_and_nothing_but_http_is() {
        let split = |url| Address::split_off(url).map(|(address, path)| (address.origin(), path));

        assert_eq!(
            split("https://a.example/token?x=1"),
            Some(("https://a.example".to_owned(), "/token?x=1".to_owned()))
        );
        assert_eq!(
            split("http://127.0.0.1:81"),
            Some(("http://127.0.0.1:81".to_owned(), "/".to_owned()))
        );

        for url in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "https://",
            "https://user@a.example/",
            "https://a.example/a b",
            "https://a.example/a\r\nb",
        ] {
            assert_eq!(split(url), None, "{url:?}");
        }
    }

    #[test]
    fn the_address_of_a_camera_is_read_as_a_browser_does_and_told_without_a_password() {
        let split = |url| {
            Address::of_a_camera(url)
                .map(|(address, path)| (address.origin(), path))
                .unwrap()
        };

        assert_eq!(
            split("HTTP://camera.lan:8080/live view?action=stream#top"),
            (
                "http://camera.lan:8080".to_owned(),
                "/live%20view?action=stream".to_owned()
            )
        );

        let refused = Address::of_a_camera("http://me:secret@camera.lan/live").unwrap_err();

        assert_eq!(
            refused.to_string(),
            "the address of the camera at camera.lan cannot be asked"
        );
    }

    #[test]
    fn what_is_not_a_host_is_refused() {
        for text in [
            "",
            "a b",
            "voron:",
            "voron:0",
            "voron:+80",
            "voron:99999",
            "host/path",
            "fe80::1",
            "[voron]",
            "https://",
            "ftp://voron",
            "https://owner:secret@voron",
            "https://voron/a?b",
            "https://voron/a b",
        ] {
            assert!(text.parse::<Address>().is_err(), "{text:?}");
        }
    }
}
