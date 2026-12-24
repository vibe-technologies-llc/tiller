use std::{
    fmt::{self, Debug, Formatter},
    future::pending,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    sync::Arc,
};

use axum::http::{HeaderMap, header};
use tiller_config::Network;
use tiller_protocol::Secret;

use super::{Refusal, broker_rights::BrokerRights};
use crate::cloudflare::{Voucher, came_through_cloudflare};

const FORWARDED_FOR: &str = "x-forwarded-for";
const FOR_CLOUDFLARE: &str = "Bearer oauth:";
const SIGNS_OF_A_PROXY: [&str; 3] = [FORWARDED_FOR, "x-real-ip", "forwarded"];

#[derive(Clone, Debug)]
pub(super) enum Guest {
    Trusted,
    Vouched(Voucher),
    KeyHolder(Secret),
    Broker(BrokerRights),
    User { name: String, key_id: String },
}

#[derive(Clone, Debug)]
pub(super) struct Pass {
    pub guest: Guest,
    pub restores: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Whereabouts {
    pub address: IpAddr,
    pub is_the_callers_own: bool,
}

#[derive(Clone)]
pub struct Visitor {
    pub(super) whereabouts: Whereabouts,
    pub(super) voucher: Option<Voucher>,
    pub(super) standing: Result<Pass, Refusal>,
    pub(super) came_to: Option<Arc<str>>,
}

impl Visitor {
    pub(super) fn a_stranger(
        whereabouts: Whereabouts,
        voucher: Option<Voucher>,
        headers: &HeaderMap,
    ) -> Self {
        Self {
            whereabouts,
            voucher,
            standing: Err(Refusal::Unknown),
            came_to: site_named_in(headers),
        }
    }

    pub(super) fn over_a_broker(rights: BrokerRights, restores: u64) -> Self {
        Self {
            whereabouts: Whereabouts {
                address: IpAddr::from(Ipv4Addr::UNSPECIFIED),
                is_the_callers_own: false,
            },
            voucher: None,
            standing: Ok(Pass {
                guest: Guest::Broker(rights),
                restores,
            }),
            came_to: None,
        }
    }

    pub fn came_to(&self) -> Option<&str> {
        self.came_to.as_deref()
    }

    pub fn address(&self) -> IpAddr {
        self.whereabouts.address
    }

    pub(super) fn pass(&self) -> Result<&Pass, Refusal> {
        self.standing.as_ref().map_err(|refusal| *refusal)
    }

    pub(crate) fn on_a_connection(self) -> Self {
        let standing = self.standing.map_err(|refusal| match refusal {
            Refusal::LoginsForced => Refusal::Unknown,
            other => other,
        });

        Self { standing, ..self }
    }

    pub(super) fn holding(&self, pass: Pass) -> Self {
        Self {
            standing: Ok(pass),
            ..self.clone()
        }
    }

    pub(crate) async fn voucher_runs_out(&self) {
        let lent = match &self.standing {
            Ok(Pass {
                guest: Guest::Vouched(voucher),
                ..
            }) => Some(voucher),
            _ => None,
        };

        match self.voucher.as_ref().or(lent) {
            Some(voucher) => voucher.runs_out().await,
            None => pending().await,
        }
    }

    #[cfg(test)]
    pub fn nobody() -> Self {
        Self {
            whereabouts: Whereabouts {
                address: IpAddr::from([203, 0, 113, 7]),
                is_the_callers_own: true,
            },
            voucher: None,
            standing: Err(Refusal::Unknown),
            came_to: None,
        }
    }
}

fn site_named_in(headers: &HeaderMap) -> Option<Arc<str>> {
    let said = |name: &str| headers.get(name)?.to_str().ok();

    let scheme = match said("x-forwarded-proto").or_else(|| said("x-scheme")) {
        Some("https") => "https",
        _ => "http",
    };
    let host = said(header::HOST.as_str()).filter(|host| !host.is_empty())?;

    Some(format!("{scheme}://{host}").into())
}

impl Debug for Visitor {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Visitor")
            .field("address", &self.whereabouts.address)
            .field("standing", &self.standing)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Default)]
pub(super) struct Credentials {
    pub access_token: Option<Secret>,
    pub api_key: Option<Secret>,
    pub one_shot_token: Option<Secret>,
}

impl Credentials {
    pub fn sent_with(headers: &HeaderMap, query: &str) -> Self {
        let header = |name| headers.get(name).and_then(|value| value.to_str().ok());

        let argument = |name| {
            form_urlencoded::parse(query.as_bytes())
                .filter(|(key, _)| key == name)
                .last()
                .map(|(_, value)| Secret::new(value))
        };

        let is_for_us =
            |shown: &&str| !came_through_cloudflare(headers) || !shown.starts_with(FOR_CLOUDFLARE);

        let access_token = match header(header::AUTHORIZATION.as_str()).filter(is_for_us) {
            Some(authorization) => authorization.strip_prefix("Bearer ").map(Secret::new),
            None => header("x-access-token")
                .map(Secret::new)
                .or_else(|| argument("access_token")),
        };

        Self {
            access_token: access_token.filter(says_something),
            api_key: header("x-api-key").map(Secret::new).filter(says_something),
            one_shot_token: argument("token"),
        }
    }

    pub fn introduced_with(access_token: Option<Secret>, api_key: Option<Secret>) -> Self {
        let access_token = access_token.filter(says_something);

        Self {
            api_key: api_key.filter(|key| says_something(key) && access_token.is_none()),
            access_token,
            one_shot_token: None,
        }
    }

    pub fn are_none(&self) -> bool {
        self.access_token.is_none() && self.api_key.is_none() && self.one_shot_token.is_none()
    }
}

fn says_something(secret: &Secret) -> bool {
    !secret.reveal().trim().is_empty()
}

pub(super) fn whereabouts(
    peer: SocketAddr,
    headers: &HeaderMap,
    proxies: &[Network],
) -> Whereabouts {
    let forwarded = as_forwarded(peer, headers, proxies);

    Whereabouts {
        is_the_callers_own: forwarded.is_the_callers_own && !came_through_cloudflare(headers),
        ..forwarded
    }
}

fn as_forwarded(peer: SocketAddr, headers: &HeaderMap, proxies: &[Network]) -> Whereabouts {
    let peer = peer.ip().to_canonical();
    let is_a_proxy = |address| proxies.iter().any(|proxy| proxy.contains(address));

    if !SIGNS_OF_A_PROXY
        .iter()
        .any(|sign| headers.contains_key(*sign))
    {
        return Whereabouts {
            address: peer,
            is_the_callers_own: true,
        };
    }

    let nobody_knows = Whereabouts {
        address: peer,
        is_the_callers_own: false,
    };

    if !is_a_proxy(peer) {
        tracing::debug!(%peer, "a proxy that is not among `trusted_proxies` passed on a request");

        return nobody_knows;
    }

    let mut passed_on_by = None;

    for hop in headers
        .get_all(FORWARDED_FOR)
        .iter()
        .rev()
        .flat_map(|hops| hops.to_str().unwrap_or_default().rsplit(','))
    {
        let Some(address) = address_in(hop) else {
            return nobody_knows;
        };

        passed_on_by = Some(address);

        if !is_a_proxy(address) {
            break;
        }
    }

    passed_on_by.map_or(nobody_knows, |address| Whereabouts {
        address,
        is_the_callers_own: true,
    })
}

fn address_in(hop: &str) -> Option<IpAddr> {
    let hop = hop.trim();

    hop.parse()
        .or_else(|_| hop.parse::<SocketAddr>().map(|socket| socket.ip()))
        .ok()
        .map(|address: IpAddr| address.to_canonical())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(headers: &[(&'static str, &str)]) -> HeaderMap {
        headers
            .iter()
            .map(|(name, value)| (name.parse().unwrap(), value.parse().unwrap()))
            .collect()
    }

    fn revealed(secret: Option<&Secret>) -> Option<&str> {
        secret.map(Secret::reveal)
    }

    #[test]
    fn credentials_are_found_where_moonraker_looks_for_them() {
        let bearer =
            Credentials::sent_with(&headers(&[("authorization", "Bearer jwt")]), "token=once");
        let header =
            Credentials::sent_with(&headers(&[("x-access-token", "jwt")]), "access_token=no");
        let query = Credentials::sent_with(&headers(&[("x-api-key", "key")]), "access_token=jwt");
        let blank = Credentials::sent_with(
            &headers(&[("authorization", "Basic abc"), ("x-api-key", " ")]),
            "access_token=no",
        );

        assert_eq!(revealed(bearer.access_token.as_ref()), Some("jwt"));
        assert_eq!(revealed(bearer.one_shot_token.as_ref()), Some("once"));
        assert!(bearer.api_key.is_none());
        assert_eq!(revealed(header.access_token.as_ref()), Some("jwt"));
        assert_eq!(revealed(query.access_token.as_ref()), Some("jwt"));
        assert_eq!(revealed(query.api_key.as_ref()), Some("key"));
        assert!(blank.are_none());
    }

    #[test]
    fn what_was_shown_to_cloudflare_is_not_taken_for_a_login_here() {
        let shown = ("authorization", "Bearer oauth:opaque");
        let through_cloudflare = ("cf-ray", "230b030023ae2822");

        let away = Credentials::sent_with(
            &headers(&[shown, through_cloudflare, ("x-access-token", "jwt")]),
            "",
        );
        let ours_away = Credentials::sent_with(
            &headers(&[("authorization", "Bearer jwt"), through_cloudflare]),
            "",
        );
        let at_home = Credentials::sent_with(&headers(&[shown]), "");

        assert_eq!(revealed(away.access_token.as_ref()), Some("jwt"));
        assert_eq!(revealed(ours_away.access_token.as_ref()), Some("jwt"));
        assert_eq!(
            revealed(at_home.access_token.as_ref()),
            Some("oauth:opaque")
        );
    }

    #[test]
    fn a_forwarded_address_is_believed_only_from_a_known_proxy() {
        let proxies: Vec<Network> = ["127.0.0.0/8", "192.168.1.2"]
            .map(|network| network.to_owned().try_into().unwrap())
            .to_vec();

        for (peer, sent, expected) in [
            ("127.0.0.1:9", vec![], ("127.0.0.1", true)),
            ("[::ffff:192.168.1.7]:9", vec![], ("192.168.1.7", true)),
            (
                "127.0.0.1:9",
                vec![("x-forwarded-for", "203.0.113.7")],
                ("203.0.113.7", true),
            ),
            (
                "127.0.0.1:9",
                vec![("x-forwarded-for", "10.0.0.1, 203.0.113.7")],
                ("203.0.113.7", true),
            ),
            (
                "127.0.0.1:9",
                vec![
                    ("x-forwarded-for", "203.0.113.7"),
                    ("x-forwarded-for", "192.168.1.2:4711"),
                ],
                ("203.0.113.7", true),
            ),
            (
                "127.0.0.1:9",
                vec![("x-forwarded-for", "[2001:db8::1]:80")],
                ("2001:db8::1", true),
            ),
            (
                "192.168.1.9:9",
                vec![("x-forwarded-for", "127.0.0.1")],
                ("192.168.1.9", false),
            ),
            (
                "127.0.0.1:9",
                vec![("x-forwarded-for", "unknown")],
                ("127.0.0.1", false),
            ),
            (
                "127.0.0.1:9",
                vec![("x-forwarded-for", "")],
                ("127.0.0.1", false),
            ),
            (
                "127.0.0.1:9",
                vec![("x-real-ip", "192.168.1.7")],
                ("127.0.0.1", false),
            ),
            (
                "127.0.0.1:9",
                vec![("x-forwarded-for", "127.0.0.1")],
                ("127.0.0.1", true),
            ),
            (
                "127.0.0.1:9",
                vec![("cf-ray", "230b030023ae2822")],
                ("127.0.0.1", false),
            ),
            (
                "172.18.0.3:9",
                vec![("cdn-loop", "cloudflare")],
                ("172.18.0.3", false),
            ),
            (
                "127.0.0.1:9",
                vec![
                    ("x-forwarded-for", "192.168.1.7"),
                    ("cf-connecting-ip", "192.168.1.7"),
                ],
                ("192.168.1.7", false),
            ),
        ] {
            let found = whereabouts(peer.parse().unwrap(), &headers(&sent), &proxies);

            assert_eq!(
                (found.address.to_string().as_str(), found.is_the_callers_own),
                expected,
                "{peer} {sent:?}"
            );
        }
    }
}
