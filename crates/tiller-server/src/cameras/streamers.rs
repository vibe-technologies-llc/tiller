use std::{collections::BTreeMap, net::Ipv4Addr, num::NonZeroU16};

use percent_encoding::{NON_ALPHANUMERIC, percent_decode_str, percent_encode};
use thiserror::Error;
use tiller_config::{Config, StreamerPath, StreamerSection};

use super::address::taken_apart;
use crate::{Registry, web};

const SERVED_BESIDE_THE_REGISTRY: [&str; 9] = [
    "access",
    "api",
    "debug",
    "klippysocket",
    "machine",
    "printer",
    "server",
    "tiller",
    "websocket",
];
const CREDENTIALS_IN_A_QUERY: [&str; 4] = ["token", "access_token", "camera_token", "hls_token"];

#[derive(Debug, PartialEq, Eq, Error)]
pub enum NamedPathError {
    #[error(
        "\"{path}\" under `[cameras.paths]` would hide what tillerd serves itself at \"/{hidden}\""
    )]
    HidesOurs { path: StreamerPath, hidden: String },
    #[error(
        "\"{path}\" under `[cameras.paths]` leads to port {port}, where tillerd itself answers \
         and no streamer"
    )]
    LeadsToUs {
        path: StreamerPath,
        port: NonZeroU16,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AtStreamer {
    pub port: NonZeroU16,
    pub path_and_query: String,
}

#[derive(Debug, PartialEq, Eq)]
pub struct SignedPlace {
    pub port: NonZeroU16,
    pub path: String,
    pub query: Vec<(String, String)>,
}

pub struct PassedOnHere {
    pub path_and_query: String,
    pub streamer: AtStreamer,
}

impl PassedOnHere {
    pub fn of(address: &str, paths: &BTreeMap<StreamerPath, StreamerSection>) -> Option<Self> {
        let is_read_in_two_ways = address.trim_start().starts_with("//")
            || address.contains(|sign: char| sign.is_control() || sign == '\\');

        if is_read_in_two_ways {
            return None;
        }

        let path_and_query = as_a_path(address);
        let asked = path_and_query.split('#').next().unwrap_or_default();
        let (path, query) = match asked.split_once('?') {
            Some((path, query)) => (path, Some(query)),
            None => (asked, None),
        };

        let streamer = AtStreamer::of(paths, path, query)?;

        Some(Self {
            path_and_query,
            streamer,
        })
    }
}

pub fn as_a_path(address: &str) -> String {
    let address = address.trim();
    let plain = taken_apart(address).map_or_else(|| address.to_owned(), |(plain, _)| plain);

    format!("/{}", plain.trim_start_matches('/'))
}

pub fn named_path<'a>(
    paths: &'a BTreeMap<StreamerPath, StreamerSection>,
    path: &str,
) -> Option<&'a StreamerPath> {
    paths
        .keys()
        .filter(|name| name.rest_of(path).is_some())
        .max_by_key(|name| name.as_str().len())
}

impl AtStreamer {
    pub fn of(
        paths: &BTreeMap<StreamerPath, StreamerSection>,
        path: &str,
        query: Option<&str>,
    ) -> Option<Self> {
        let named = named_path(paths, path)?;
        let streamer = &paths[named];
        let rest = named.rest_of(path).filter(|rest| !climbs(rest))?;

        let folder = streamer.path.as_ref().map_or("", StreamerPath::as_str);
        let path = match (folder, rest) {
            ("", "") => "/".to_owned(),
            _ => format!("{folder}{rest}"),
        };

        let path_and_query = match without_credentials(query.unwrap_or_default()).as_str() {
            "" => path,
            query => format!("{path}?{query}"),
        };

        Some(Self {
            port: streamer.port,
            path_and_query,
        })
    }

    pub fn as_signed(&self) -> SignedPlace {
        let (path, query) = self
            .path_and_query
            .split_once('?')
            .unwrap_or((&self.path_and_query, ""));
        let path = percent_decode_str(path).collect::<Vec<u8>>();

        SignedPlace {
            port: self.port,
            path: percent_encode(&path, NON_ALPHANUMERIC).to_string(),
            query: form_urlencoded::parse(query.as_bytes())
                .into_owned()
                .collect(),
        }
    }

    pub fn authority(&self) -> String {
        format!("{}:{}", Ipv4Addr::LOCALHOST, self.port)
    }
}

pub fn refuse_unfit_paths(config: &Config, registry: &Registry) -> Result<(), NamedPathError> {
    for (path, streamer) in &config.cameras.paths {
        let name = path.first_name();

        if is_served_by_us(name, registry) {
            return Err(NamedPathError::HidesOurs {
                path: path.clone(),
                hidden: name.to_owned(),
            });
        }

        if streamer.port.get() == config.server.port {
            return Err(NamedPathError::LeadsToUs {
                path: path.clone(),
                port: streamer.port,
            });
        }
    }

    Ok(())
}

fn is_served_by_us(name: &str, registry: &Registry) -> bool {
    SERVED_BESIDE_THE_REGISTRY.contains(&name)
        || web::is_on_the_website(name)
        || registry
            .routes()
            .any(|(route, _)| route.path.split('/').nth(1) == Some(name))
}

fn climbs(path: &str) -> bool {
    percent_decode_str(path)
        .collect::<Vec<u8>>()
        .split(|sign| matches!(sign, b'/' | b'\\'))
        .any(|name| matches!(name, b"." | b".."))
}

fn without_credentials(query: &str) -> String {
    let is_a_credential = |said: &&str| {
        form_urlencoded::parse(said.as_bytes())
            .any(|(name, _)| CREDENTIALS_IN_A_QUERY.contains(&name.as_ref()))
    };

    query
        .split('&')
        .filter(|said| !is_a_credential(said))
        .collect::<Vec<_>>()
        .join("&")
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::components;

    fn paths(written: Value) -> BTreeMap<StreamerPath, StreamerSection> {
        serde_json::from_value(written).unwrap()
    }

    fn refused(path: &str, port: u16) -> Option<NamedPathError> {
        let mut config = Config::default();
        let mut registry = Registry::default();

        config.cameras.paths = paths(json!({path: {"port": port}}));
        components::register(&mut registry).unwrap();

        refuse_unfit_paths(&config, &registry).err()
    }

    #[test]
    fn what_is_below_a_named_path_is_asked_for_at_its_streamer() {
        let paths = paths(json!({
            "/webcam": {"port": 8080},
            "/webcam/door": {"port": 8081, "path": "/cams/door"},
        }));
        let at = |path: &str, query| {
            AtStreamer::of(&paths, path, query)
                .map(|at| format!("{}{}", at.authority(), at.path_and_query))
        };

        for (path, query, expected) in [
            ("/webcam", None, "127.0.0.1:8080/"),
            (
                "/webcam/",
                Some("action=stream"),
                "127.0.0.1:8080/?action=stream",
            ),
            ("/webcam/a/b%20c", None, "127.0.0.1:8080/a/b%20c"),
            ("/webcam/door", Some("x"), "127.0.0.1:8081/cams/door?x"),
            ("/webcam/door/a", None, "127.0.0.1:8081/cams/door/a"),
            ("/webcam/doors", None, "127.0.0.1:8080/doors"),
            (
                "/webcam/http://camera.lan/",
                None,
                "127.0.0.1:8080/http://camera.lan/",
            ),
        ] {
            assert_eq!(at(path, query).as_deref(), Some(expected), "{path}");
        }

        for path in [
            "/",
            "/webcams",
            "/server/info",
            "/webcam/..",
            "/webcam/a/../b",
            "/webcam/%2e%2E/b",
            "/webcam/a%2f..%2fb",
            "/webcam/a%5c..%5cb",
            "/webcam/./b",
        ] {
            assert_eq!(at(path, None), None, "{path}");
        }
    }

    #[test]
    fn an_address_is_passed_on_here_only_if_every_browser_reads_it_so() {
        let paths = paths(json!({"/webcam": {"port": 8080}}));
        let here = |address: &str| {
            PassedOnHere::of(address, &paths)
                .map(|here| (here.path_and_query, here.streamer.path_and_query))
        };

        for (address, whole, asked) in [
            ("/webcam/?a=1", "/webcam/?a=1", "/?a=1"),
            ("webcam", "/webcam", "/"),
            (" /webcam/?a=1#now ", "/webcam/?a=1#now", "/?a=1"),
            ("/webcam/?camera_token=old&a=1", "/webcam/?a=1", "/?a=1"),
        ] {
            assert_eq!(
                here(address),
                Some((whole.to_owned(), asked.to_owned())),
                "{address}"
            );
        }

        for address in [
            "",
            "//webcam/",
            "/webcam2/",
            "/webcam/../server/info",
            "/webcam/.\t./server/info",
            "/webcam\\..\\server",
            "http://camera.lan/webcam/",
            "http:/webcam/",
        ] {
            assert_eq!(here(address), None, "{address:?}");
        }
    }

    #[test]
    fn a_place_is_signed_alike_however_a_browser_writes_it() {
        let signed = |path_and_query: &str| {
            AtStreamer {
                port: NonZeroU16::MIN,
                path_and_query: path_and_query.to_owned(),
            }
            .as_signed()
        };

        for (stored, sent) in [
            ("/?stream", "/?stream="),
            ("/a b", "/a%20b"),
            ("/k\u{fc}che?src=k\u{fc}che", "/k%C3%BCche?src=k%C3%BCche"),
            ("/a?src=rtsp%3A%2F%2Fbed", "/a?src=rtsp://bed"),
        ] {
            assert_eq!(signed(stored), signed(sent), "{stored}");
        }

        for (stored, sent) in [
            ("/a", "/b"),
            ("/a?src=bed", "/a?src=door"),
            ("/a?src=bed", "/a?src=bed&src=door"),
            ("/a?src=bed", "/a"),
        ] {
            assert_ne!(signed(stored), signed(sent), "{stored}");
        }
    }

    #[test]
    fn a_login_in_a_query_stays_here() {
        for (query, passed_on) in [
            (
                "action=stream&token=once&timestamp=5",
                "action=stream&timestamp=5",
            ),
            ("access_token=jwt", ""),
            ("camera_token=key.17.signature?5&n=1", "n=1"),
            ("%74oken=once&a=%26", "a=%26"),
            ("tokens=3", "tokens=3"),
        ] {
            assert_eq!(without_credentials(query), passed_on, "{query}");
        }
    }

    #[test]
    fn a_path_that_would_hide_ours_is_refused() {
        for path in [
            "/server",
            "/server/webcam",
            "/printer",
            "/api",
            "/access",
            "/machine",
            "/debug",
            "/websocket",
            "/klippysocket",
            "/tiller/camera",
            "/files",
            "/cameras",
        ] {
            assert!(
                matches!(refused(path, 8080), Some(NamedPathError::HidesOurs { .. })),
                "{path}"
            );
        }

        assert_eq!(refused("/webcam", 8080), None);
        assert_eq!(refused("/server2", 8080), None);
    }

    #[test]
    fn our_own_port_is_no_streamer() {
        assert!(matches!(
            refused("/webcam", 7125),
            Some(NamedPathError::LeadsToUs { .. })
        ));
    }
}
