use std::{
    fmt::{self, Debug, Formatter},
    net::{IpAddr, SocketAddr},
};

use axum::http::{HeaderMap, header};

use crate::ApiError;

#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    pub fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    pub fn reveal(&self) -> &str {
        &self.0
    }
}

impl Debug for Secret {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Secret")
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Credentials {
    pub access_token: Option<Secret>,
    pub api_key: Option<Secret>,
    pub one_shot_token: Option<Secret>,
}

impl Credentials {
    fn sent_with(headers: &HeaderMap, query: &str) -> Self {
        let header = |name| headers.get(name).and_then(|value| value.to_str().ok());

        let argument = |name| {
            form_urlencoded::parse(query.as_bytes())
                .filter(|(key, _)| key == name)
                .last()
                .map(|(_, value)| Secret::new(value))
        };

        let access_token = match header(header::AUTHORIZATION.as_str()) {
            Some(authorization) => authorization.strip_prefix("Bearer ").map(Secret::new),
            None => header("x-access-token")
                .map(Secret::new)
                .or_else(|| argument("access_token")),
        };

        Self {
            access_token,
            api_key: header("x-api-key").map(Secret::new),
            one_shot_token: argument("token"),
        }
    }
}

#[derive(Clone)]
pub struct Visitor {
    pub address: IpAddr,
    pub headers: HeaderMap,
    pub credentials: Credentials,
}

impl Visitor {
    pub fn new(address: SocketAddr, headers: HeaderMap, query: &str) -> Self {
        Self {
            address: address.ip().to_canonical(),
            credentials: Credentials::sent_with(&headers, query),
            headers,
        }
    }

    #[must_use]
    pub fn presenting(&self, access_token: Option<Secret>, api_key: Option<Secret>) -> Self {
        let mut visitor = self.clone();

        if access_token.is_some() || api_key.is_some() {
            visitor.credentials = Credentials {
                access_token,
                api_key,
                one_shot_token: None,
            };
        }

        visitor
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose<'a> {
    Connect,
    Bridge,
    Identify,
    Listen,
    Call(&'a str),
}

#[derive(Debug, Default)]
pub struct Access {}

impl Access {
    #[allow(clippy::unnecessary_wraps, clippy::unused_self)]
    pub fn admit(&self, _visitor: &Visitor, _purpose: Purpose<'_>) -> Result<(), ApiError> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn visitor(address: &str, headers: &[(&'static str, &str)], query: &str) -> Visitor {
        let headers = headers
            .iter()
            .map(|(name, value)| (name.parse().unwrap(), value.parse().unwrap()))
            .collect();

        Visitor::new(address.parse().unwrap(), headers, query)
    }

    #[test]
    fn credentials_are_found_where_moonraker_looks_for_them() {
        let bearer = visitor("[::1]:9", &[("authorization", "Bearer jwt")], "token=once");
        let header = visitor("[::1]:9", &[("x-access-token", "jwt")], "access_token=no");
        let query = visitor("[::1]:9", &[("x-api-key", "key")], "access_token=jwt");

        assert_eq!(
            bearer.credentials,
            Credentials {
                access_token: Some(Secret::new("jwt")),
                api_key: None,
                one_shot_token: Some(Secret::new("once")),
            }
        );
        assert_eq!(header.credentials.access_token, Some(Secret::new("jwt")));
        assert_eq!(query.credentials.access_token, Some(Secret::new("jwt")));
        assert_eq!(query.credentials.api_key, Some(Secret::new("key")));
    }

    #[test]
    fn an_ipv4_visitor_on_an_ipv6_socket_keeps_an_ipv4_address() {
        let visitor = visitor("[::ffff:192.168.1.7]:9", &[], "");

        assert_eq!(visitor.address, IpAddr::from([192, 168, 1, 7]));
    }

    #[test]
    fn a_secret_is_not_printed() {
        assert!(!format!("{:?}", Secret::new("hunter2")).contains("hunter2"));
    }
}
