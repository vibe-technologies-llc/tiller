use tiller_protocol::Secret;

const FOLDER: &str = "/tiller/camera/";
const TOKEN: &str = "camera_token=";

pub fn is_ours(address: &str) -> bool {
    address.starts_with(FOLDER)
}

pub fn path_of(address: &str) -> &str {
    address
        .split_once("://")
        .and_then(|(_, rest)| rest.find('/').map(|start| &rest[start..]))
        .unwrap_or(address)
}

pub fn with_token(address: &str, token: &Secret) -> String {
    let joint = if address.contains('?') { '&' } else { '?' };

    format!("{address}{joint}{TOKEN}{}", token.reveal())
}

pub fn without_token(address: String) -> String {
    let Some((place, query)) = address
        .split_once('?')
        .filter(|_| is_ours(path_of(&address)))
    else {
        return address;
    };

    let kept = query
        .split('&')
        .filter(|said| !said.starts_with(TOKEN))
        .collect::<Vec<_>>();

    if kept.is_empty() {
        place.to_owned()
    } else {
        format!("{place}?{}", kept.join("&"))
    }
}

pub fn token_in(query: &str) -> Option<Secret> {
    let shown = query.split('&').find_map(|said| said.strip_prefix(TOKEN))?;
    let (token, _what_a_client_put_behind_it) = shown.split_once('?').unwrap_or((shown, ""));

    Some(Secret::new(token))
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

    #[test]
    fn an_address_loses_its_token_and_nothing_else() {
        let told = with_token(PLAIN, &token());
        let without_a_query = "/tiller/camera/bed";
        let of_somebody_else = "http://camera.lan/live?camera_token=theirs";

        assert_eq!(told, format!("{PLAIN}&camera_token=key.17.signature"));
        assert_eq!(without_token(told.clone()), PLAIN);
        assert_eq!(without_token(format!("{told}?123")), PLAIN);
        assert_eq!(
            without_token(format!("{told}&timestamp=5")),
            format!("{PLAIN}&timestamp=5")
        );
        assert_eq!(without_token(PLAIN.to_owned()), PLAIN);
        assert_eq!(
            without_token(with_token(without_a_query, &token())),
            without_a_query
        );
        assert_eq!(without_token(of_somebody_else.to_owned()), of_somebody_else);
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
