use serde::{Deserialize, Serialize};

use crate::ConfigError;

const ANYTHING: &str = "*";

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct OriginPattern(String);

impl OriginPattern {
    pub fn matches(&self, origin: &str) -> bool {
        glob(self.0.as_bytes(), origin.to_ascii_lowercase().as_bytes())
    }
}

impl TryFrom<String> for OriginPattern {
    type Error = ConfigError;

    fn try_from(pattern: String) -> Result<Self, Self::Error> {
        let trimmed = pattern.trim().to_ascii_lowercase();
        let trimmed = trimmed.strip_suffix('/').unwrap_or(&trimmed);

        if trimmed == ANYTHING || ends_in_a_fixed_domain(trimmed) {
            Ok(Self(trimmed.to_owned()))
        } else {
            Err(ConfigError::OriginPattern { pattern })
        }
    }
}

impl From<OriginPattern> for String {
    fn from(pattern: OriginPattern) -> Self {
        pattern.0
    }
}

fn ends_in_a_fixed_domain(pattern: &str) -> bool {
    let authority = pattern.split_once("://").map_or(pattern, |(_, rest)| rest);

    let host = match authority.rsplit_once(':') {
        Some((host, port)) if is_a_port(port) => host,
        _ => authority,
    };

    let last_label = host.rsplit('.').next().unwrap_or_default();

    !last_label.is_empty() && !last_label.contains(['*', '/'])
}

fn is_a_port(text: &str) -> bool {
    text == ANYTHING || !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

fn glob(pattern: &[u8], text: &[u8]) -> bool {
    let mut pieces = pattern.split(|byte| *byte == b'*');

    let first = pieces.next().unwrap_or_default();

    let Some(mut rest) = text.strip_prefix(first) else {
        return false;
    };

    let mut pieces = pieces.peekable();

    if pieces.peek().is_none() {
        return rest.is_empty();
    }

    while let Some(piece) = pieces.next() {
        if pieces.peek().is_none() {
            return rest.ends_with(piece);
        }

        let Some(found) = position(rest, piece) else {
            return false;
        };

        rest = &rest[found + piece.len()..];
    }

    true
}

fn position(text: &[u8], piece: &[u8]) -> Option<usize> {
    (0..=text.len().checked_sub(piece.len())?).find(|at| text[*at..].starts_with(piece))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pattern(text: &str) -> OriginPattern {
        OriginPattern::try_from(text.to_owned()).unwrap()
    }

    #[test]
    fn a_star_stands_for_a_subdomain_a_scheme_or_a_port() {
        assert!(pattern("http://klipper.local").matches("http://klipper.local"));
        assert!(pattern("http://Klipper.local/").matches("http://klipper.local"));
        assert!(pattern("*.local").matches("http://klipper.local"));
        assert!(pattern("*://localhost:*").matches("https://localhost:8080"));
        assert!(pattern("http://[::1]").matches("http://[::1]"));
        assert!(pattern("*").matches("null"));
    }

    #[test]
    fn another_site_does_not_match() {
        assert!(!pattern("http://klipper.local").matches("http://klipper.local.evil.com"));
        assert!(!pattern("http://klipper.local").matches("http://klipper.local:8080"));
        assert!(!pattern("*.local").matches("http://klipper.local.evil.com"));
        assert!(!pattern("*://localhost:*").matches("http://localhost"));
    }

    #[test]
    fn a_pattern_that_any_domain_could_satisfy_is_refused() {
        for text in [
            "http://printer.*",
            "http://192.168.1.*",
            "http://*",
            "",
            "http://",
        ] {
            assert!(OriginPattern::try_from(text.to_owned()).is_err(), "{text}");
        }
    }
}
