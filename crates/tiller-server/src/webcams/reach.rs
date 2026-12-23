use std::time::Duration;

use axum::http::{Request, Uri, header, request::Builder, uri::PathAndQuery};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use percent_encoding::percent_decode_str;
use tokio::{
    io::{AsyncBufReadExt as _, AsyncReadExt as _, AsyncWriteExt as _, BufReader},
    net::TcpStream,
    time::timeout,
};

use crate::way_out::Origin;

const PORT_OF_RELATIVE_ADDRESSES: u16 = 80;
const USER_AGENT: &str = concat!("tillerd/", env!("CARGO_PKG_VERSION"));
const LONGEST_STATUS_LINE: u64 = 1024;

pub fn resolved(address: &str) -> String {
    if address.is_empty() || names_its_host(address) {
        return address.to_owned();
    }

    let path = address.trim_start_matches('/');

    format!("http://127.0.0.1:{PORT_OF_RELATIVE_ADDRESSES}/{path}")
}

pub fn leads_back_to(address: &str, our_port: u16) -> bool {
    !names_its_host(address) && our_port == PORT_OF_RELATIVE_ADDRESSES
}

pub async fn answers(address: &str, within: Duration) -> bool {
    matches!(
        timeout(within, status_of(address)).await,
        Ok(Some(200..=299))
    )
}

fn names_its_host(address: &str) -> bool {
    address.split_once("://").is_some_and(|(scheme, rest)| {
        let is_scheme = !scheme.is_empty()
            && scheme
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');

        is_scheme && !rest.is_empty() && !rest.starts_with('/')
    })
}

#[derive(Debug, PartialEq, Eq)]
struct Asking {
    host_and_port: String,
    head: String,
}

impl Asking {
    fn of(address: &str) -> Option<Self> {
        let uri: Uri = address.parse().ok()?;

        if uri.scheme_str() != Some("http") {
            return None;
        }

        let authority = uri.authority()?.as_str();
        let (credentials, host) = match authority.rsplit_once('@') {
            Some((credentials, host)) => (Some(credentials), host),
            None => (None, authority),
        };

        let host_and_port = match uri.port_u16() {
            Some(_) => host.to_owned(),
            None => format!("{host}:80"),
        };
        let query = uri.query().map_or_default(|query| format!("?{query}"));
        let authorization = credentials.map_or_default(authorization_for);

        Some(Self {
            host_and_port,
            head: format!(
                "GET {}{query} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: {USER_AGENT}\r\n\
                 Accept: */*\r\nConnection: close\r\n{authorization}\r\n",
                uri.path()
            ),
        })
    }
}

pub fn request_for(address: &str) -> Option<(Origin, Builder)> {
    let uri: Uri = address.parse().ok()?;
    let is_encrypted = match uri.scheme_str()? {
        "http" => false,
        "https" => true,
        _ => return None,
    };

    let authority = uri.authority()?;
    let host = authority
        .host()
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_owned();
    let usual = if is_encrypted { 443 } else { 80 };

    let origin = Origin {
        is_encrypted,
        host,
        port: authority.port_u16().unwrap_or(usual),
    };

    let path = uri.path_and_query().map_or("/", PathAndQuery::as_str);
    let asking = Request::get(path).header(header::ACCEPT, "*/*");
    let asking = match authority.as_str().rsplit_once('@') {
        Some((credentials, _)) => asking.header(header::AUTHORIZATION, basic(credentials)),
        None => asking,
    };

    Some((origin, asking))
}

fn authorization_for(credentials: &str) -> String {
    format!("Authorization: {}\r\n", basic(credentials))
}

fn basic(credentials: &str) -> String {
    let (user, password) = credentials.split_once(':').unwrap_or((credentials, ""));
    let decoded = |part| percent_decode_str(part).collect::<Vec<u8>>();

    let pair = [decoded(user), decoded(password)].join(&b':');

    format!("Basic {}", STANDARD.encode(pair))
}

async fn status_of(address: &str) -> Option<u16> {
    let asking = Asking::of(address)?;

    let mut stream = TcpStream::connect(&asking.host_and_port).await.ok()?;

    stream.write_all(asking.head.as_bytes()).await.ok()?;

    let mut line = Vec::new();

    BufReader::new(stream.take(LONGEST_STATUS_LINE))
        .read_until(b'\n', &mut line)
        .await
        .ok()?;

    status_in(&line)
}

fn status_in(line: &[u8]) -> Option<u16> {
    let mut words = line.split(u8::is_ascii_whitespace);

    if !words.next()?.starts_with(b"HTTP/") {
        return None;
    }

    str::from_utf8(words.next()?).ok()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_without_a_host_is_on_this_one_at_port_80() {
        for (said, resolved_to) in [
            (
                "/webcam/?action=snapshot",
                "http://127.0.0.1:80/webcam/?action=snapshot",
            ),
            ("webcam", "http://127.0.0.1:80/webcam"),
            ("//webcam", "http://127.0.0.1:80/webcam"),
            (
                "/proxy?to=http://cam",
                "http://127.0.0.1:80/proxy?to=http://cam",
            ),
            ("http://camera.lan/snap", "http://camera.lan/snap"),
            ("rtsp://camera.lan:554/live", "rtsp://camera.lan:554/live"),
            ("", ""),
        ] {
            assert_eq!(resolved(said), resolved_to, "{said}");
        }
    }

    #[test]
    fn a_camera_is_asked_for_exactly_its_own_address() {
        let asking = Asking::of("http://[::1]/snap?action=snapshot#now").unwrap();

        assert_eq!(asking.host_and_port, "[::1]:80");
        assert!(
            asking
                .head
                .starts_with("GET /snap?action=snapshot HTTP/1.1\r\nHost: [::1]\r\n")
        );
    }

    #[test]
    fn credentials_in_an_address_are_sent_as_credentials() {
        let asking = Asking::of("http://viewer:p%40ss@camera.lan:8080").unwrap();

        assert_eq!(asking.host_and_port, "camera.lan:8080");
        assert!(
            asking
                .head
                .starts_with("GET / HTTP/1.1\r\nHost: camera.lan:8080\r\n")
        );
        assert!(
            asking
                .head
                .contains("\r\nAuthorization: Basic dmlld2VyOnBAc3M=\r\n")
        );
        assert!(!asking.head.contains("p%40ss"));
    }

    #[test]
    fn an_address_that_could_say_more_than_an_address_is_not_asked() {
        for address in [
            "http://camera.lan/a b",
            "http://camera.lan/\r\nX-Injected: 1",
            "http://camera.lan\r\n/",
            "https://camera.lan/snap",
            "rtsp://camera.lan/live",
            "file:///etc/passwd",
        ] {
            assert_eq!(Asking::of(address), None, "{address:?}");
        }
    }
}
