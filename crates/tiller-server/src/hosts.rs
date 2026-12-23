use std::{borrow::Cow, fs, net::IpAddr};

use axum::http::{HeaderMap, HeaderValue, header};
use tiller_config::{HostPattern, PublicHost};

use crate::ApiError;

const OWN_NAME: &str = "/proc/sys/kernel/hostname";
const ON_THE_LOCAL_LINK: &str = ".local";
const LONGEST_NAME: usize = 253;

pub fn refuse_unknown(
    headers: &HeaderMap,
    allowed: &[HostPattern],
    public: Option<&PublicHost>,
) -> Result<(), ApiError> {
    for name in named_in(headers) {
        let is_public = public.is_some_and(|public| public.is(&name));

        if !is_public && !is_known(&name, allowed, own_name) {
            let name = name.chars().take(LONGEST_NAME).collect();

            return Err(ApiError::UnknownHost(name));
        }
    }

    Ok(())
}

pub fn named_in(headers: &HeaderMap) -> impl Iterator<Item = String> {
    headers
        .get_all(header::HOST)
        .iter()
        .map(|host| name_in(&readable(host)).to_owned())
}

fn own_name() -> Option<String> {
    fs::read_to_string(OWN_NAME)
        .ok()
        .map(|name| name.trim().to_owned())
}

fn readable(host: &HeaderValue) -> Cow<'_, str> {
    String::from_utf8_lossy(host.as_bytes())
}

fn name_in(host: &str) -> &str {
    let host = host.trim();

    let name = match host.rsplit_once(':') {
        Some((name, port)) if !port.contains(']') => name,
        _ => host,
    };

    name.strip_suffix('.').unwrap_or(name)
}

fn is_known(name: &str, allowed: &[HostPattern], own: impl FnOnce() -> Option<String>) -> bool {
    let bare = name
        .strip_prefix('[')
        .and_then(|name| name.strip_suffix(']'))
        .unwrap_or(name);

    let is_a_bare_name = !name.contains('.');
    let is_an_address = bare.parse::<IpAddr>().is_ok();
    let is_on_the_local_link = name.to_ascii_lowercase().ends_with(ON_THE_LOCAL_LINK);

    is_a_bare_name
        || is_an_address
        || is_on_the_local_link
        || allowed.iter().any(|pattern| pattern.matches(name))
        || own().is_some_and(|own| own.eq_ignore_ascii_case(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn knows(host: &str) -> bool {
        let headers = HeaderMap::from_iter([(
            header::HOST,
            HeaderValue::from_bytes(host.as_bytes()).unwrap(),
        )]);
        let allowed = ["printer.example.com", "*.fritz.box"]
            .map(|pattern| HostPattern::try_from(pattern.to_owned()).unwrap());

        is_known(name_in(&readable(&headers[header::HOST])), &allowed, || {
            Some("voron.workshop.example".to_owned())
        })
    }

    #[test]
    fn a_name_no_stranger_can_point_at_us_is_known() {
        for host in [
            "localhost",
            "localhost:7125",
            "127.0.0.1:7125",
            "192.168.1.7",
            "[::1]",
            "[fe80::1]:7125",
            "voron",
            "voron:80",
            "Voron.local",
            "voron.local.:7125",
            "voron.workshop.example",
            "VORON.workshop.example:7125",
            "printer.example.com:443",
            "voron.fritz.box",
        ] {
            assert!(knows(host), "{host}");
        }
    }

    #[test]
    fn a_name_somebody_else_may_have_pointed_at_us_is_not() {
        for host in [
            "evil.example",
            "evil.example:7125",
            "127.0.0.1.evil.example",
            "voron.local.evil.example",
            "evillocal.example",
            "example.com",
            "other.example.com",
            "voron.evil.example",
            "192.168.1.7.nip.io:7125",
            "évil.example",
        ] {
            assert!(!knows(host), "{host}");
        }
    }

    #[test]
    fn every_host_named_has_to_be_known() {
        let named = |hosts: &[&str]| -> HeaderMap {
            hosts
                .iter()
                .map(|host| (header::HOST, host.parse().unwrap()))
                .collect()
        };

        assert!(refuse_unknown(&named(&[]), &[], None).is_ok());
        assert!(refuse_unknown(&named(&["voron"]), &[], None).is_ok());
        assert!(matches!(
            refuse_unknown(&named(&["voron", "evil.example:80"]), &[], None),
            Err(ApiError::UnknownHost(name)) if name == "evil.example"
        ));
    }

    #[test]
    fn the_name_a_tunnel_serves_needs_no_other_setting_and_covers_no_other_name() {
        let public = PublicHost::try_from("printer.example.com".to_owned()).unwrap();
        let knows = |host: &str| {
            let headers = HeaderMap::from_iter([(header::HOST, host.parse().unwrap())]);

            refuse_unknown(&headers, &[], Some(&public)).is_ok()
        };

        assert!(knows("Printer.example.com"));
        assert!(knows("printer.example.com:443"));
        assert!(!knows("other.example.com"));
        assert!(!knows("printer.example.com.evil.example"));
    }
}
