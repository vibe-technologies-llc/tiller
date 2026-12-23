use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use tiller_protocol::Secret;

pub fn with_token(path: &str, token: &Secret) -> String {
    let joint = if path.contains('?') { '&' } else { '?' };
    let token = utf8_percent_encode(token.reveal(), NON_ALPHANUMERIC);

    format!("{path}{joint}token={token}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_is_put_on_a_path_with_and_without_a_query_and_encoded() {
        let token = Secret::new("a b&c=d");

        assert_eq!(with_token("/a.png", &token), "/a.png?token=a%20b%26c%3Dd");
        assert_eq!(
            with_token("/a.png?modified=1", &token),
            "/a.png?modified=1&token=a%20b%26c%3Dd"
        );
    }
}
