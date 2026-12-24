use tiller_protocol::Secret;

const FOLDER: &str = "/tiller/camera/";
const HLS: &str = "hls_token=";
const TOKEN: &str = "camera_token=";

pub fn is_ours(address: &str) -> bool {
    address.starts_with(FOLDER)
}

pub fn path_of(address: &str) -> &str {
    host_and_path(address).1
}

pub fn host_and_path(address: &str) -> (Option<&str>, &str) {
    let behind_a_scheme = address
        .split_once("://")
        .filter(|(scheme, _)| !scheme.contains(['/', '?', '#']));

    match behind_a_scheme {
        Some((_, rest)) => {
            let (host, path) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));

            (Some(host), path)
        }

        None => (None, address),
    }
}

pub fn with_token(address: &str, token: &Secret) -> String {
    with_named_token(address, token, TOKEN)
}

pub fn with_hls_token(address: &str, token: &Secret) -> String {
    with_named_token(address, token, HLS)
}

fn with_named_token(address: &str, token: &Secret, name: &str) -> String {
    let (asked, fragment) = split_at_the_fragment(address);
    let joint = if asked.contains('?') { '&' } else { '?' };

    format!("{asked}{joint}{name}{}{fragment}", token.reveal())
}

pub fn taken_apart(address: &str) -> Option<(String, Secret)> {
    let (asked, fragment) = split_at_the_fragment(address);
    let (place, query) = asked.split_once('?')?;
    let token = token_in(query).or_else(|| hls_parts(query).map(|(_, token, _)| token))?;

    let kept = query
        .split('&')
        .filter(|said| !said.starts_with(TOKEN) && !said.starts_with(HLS))
        .collect::<Vec<_>>();

    let plain = if kept.is_empty() {
        format!("{place}{fragment}")
    } else {
        format!("{place}?{}{fragment}", kept.join("&"))
    };

    Some((plain, token))
}

pub fn token_in(query: &str) -> Option<Secret> {
    signed_part_and_token(query).map(|(_, token)| token)
}

pub fn signed_part_and_token(query: &str) -> Option<(&str, Secret)> {
    parts(query, TOKEN).map(|(signed, token, _)| (signed, token))
}

pub fn hls_parts(query: &str) -> Option<(&str, Secret, &str)> {
    parts(query, HLS)
}

fn parts<'a>(query: &'a str, name: &str) -> Option<(&'a str, Secret, &'a str)> {
    let start = query
        .match_indices(name)
        .map(|(start, _)| start)
        .find(|start| *start == 0 || query[..*start].ends_with('&'))?;

    let signed = query[..start].trim_end_matches('&');
    let rest = &query[start + name.len()..];
    let (shown, behind) = rest.split_once('&').unwrap_or((rest, ""));
    let (token, _what_a_client_put_behind_it) = shown.split_once('?').unwrap_or((shown, ""));

    Some((signed, Secret::new(token), behind))
}

fn split_at_the_fragment(address: &str) -> (&str, &str) {
    address.split_at(address.find('#').unwrap_or(address.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAIN: &str = "http://printer.lan/tiller/camera/bed?action=stream";

    fn token() -> Secret {
        Secret::new("key.17.signature")
    }

    fn found(query: &str) -> Option<String> {
        token_in(query).map(|token| token.reveal().to_owned())
    }

    fn without_token(address: &str) -> String {
        taken_apart(address).unwrap().0
    }

    #[test]
    fn an_address_loses_its_token_and_nothing_else() {
        let told = with_token(PLAIN, &token());

        assert_eq!(told, format!("{PLAIN}&camera_token=key.17.signature"));
        assert_eq!(without_token(&told), PLAIN);
        assert_eq!(without_token(&format!("{told}?123")), PLAIN);
        assert_eq!(
            without_token(&format!("{told}&timestamp=5")),
            format!("{PLAIN}&timestamp=5")
        );
        assert!(taken_apart(PLAIN).is_none());

        for plain in [
            "/tiller/camera/bed",
            "/webcam/?",
            "/webcam/#now",
            "/webcam/?stream#now",
        ] {
            assert_eq!(without_token(&with_token(plain, &token())), plain);
        }

        assert_eq!(
            with_token("/webcam/?stream#now", &token()),
            "/webcam/?stream&camera_token=key.17.signature#now"
        );
    }

    #[test]
    fn a_host_is_found_only_where_an_address_names_one() {
        for (address, host, path) in [
            (
                PLAIN,
                Some("printer.lan"),
                "/tiller/camera/bed?action=stream",
            ),
            ("https://[::1]:7125?a", Some("[::1]:7125"), "?a"),
            ("http://printer.lan", Some("printer.lan"), ""),
            (
                "/go2rtc/a?src=rtsp://bed/x",
                None,
                "/go2rtc/a?src=rtsp://bed/x",
            ),
        ] {
            assert_eq!(host_and_path(address), (host, path), "{address}");
        }
    }

    #[test]
    fn only_what_stands_before_a_token_was_signed_with_it() {
        for (query, signed) in [
            (
                "action=stream&camera_token=key.17.signature",
                "action=stream",
            ),
            ("a=1&b&camera_token=key.17.signature&c=2", "a=1&b"),
            ("camera_token=key.17.signature&c=2", ""),
            (
                "my_camera_token=1&camera_token=key.17.signature",
                "my_camera_token=1",
            ),
        ] {
            let (found, token) = signed_part_and_token(query).unwrap();

            assert_eq!(found, signed, "{query}");
            assert_eq!(token.reveal(), "key.17.signature", "{query}");
        }
    }

    #[test]
    fn a_token_is_found_whatever_a_client_puts_behind_the_address() {
        for query in [
            "action=stream&camera_token=key.17.signature",
            "action=stream&camera_token=key.17.signature&timestamp=5",
            "action=stream&camera_token=key.17.signature?5",
            "camera_token=key.17.signature",
        ] {
            assert_eq!(found(query).as_deref(), Some(token().reveal()), "{query}");
        }

        assert_eq!(found("action=stream&token=once"), None);
    }
}
