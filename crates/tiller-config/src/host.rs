use serde::{Deserialize, Serialize};

use crate::ConfigError;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct HostPattern(String);

impl HostPattern {
    pub fn matches(&self, host: &str) -> bool {
        let host = host.to_ascii_lowercase();

        match self.0.strip_prefix('*') {
            Some(domain) => host.len() > domain.len() && host.ends_with(domain),
            None => host == self.0,
        }
    }
}

impl TryFrom<String> for HostPattern {
    type Error = ConfigError;

    fn try_from(pattern: String) -> Result<Self, Self::Error> {
        let host = pattern.trim().to_ascii_lowercase();
        let name = host.strip_prefix("*.").unwrap_or(&host);

        let is_a_name = name.split('.').all(|label| {
            !label.is_empty()
                && label
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        });

        if is_a_name {
            Ok(Self(host))
        } else {
            Err(ConfigError::HostPattern { pattern })
        }
    }
}

impl From<HostPattern> for String {
    fn from(pattern: HostPattern) -> Self {
        pattern.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pattern(text: &str) -> HostPattern {
        HostPattern::try_from(text.to_owned()).unwrap()
    }

    #[test]
    fn a_name_matches_itself_and_a_star_whatever_is_below_a_domain() {
        assert!(pattern("Printer.example.com").matches("printer.EXAMPLE.com"));
        assert!(!pattern("printer.example.com").matches("printer.example.com.evil.example"));
        assert!(pattern("*.fritz.box").matches("voron.fritz.box"));
        assert!(!pattern("*.fritz.box").matches("fritz.box"));
        assert!(!pattern("*.fritz.box").matches(".fritz.box"));
        assert!(!pattern("*.fritz.box").matches("evilfritz.box"));
    }

    #[test]
    fn what_is_no_host_is_refused() {
        for text in [
            "",
            "*",
            "*.",
            "http://printer.lan",
            "printer.lan:7125",
            "printer.*",
            "a..b",
            "printer.lan/",
        ] {
            assert!(HostPattern::try_from(text.to_owned()).is_err(), "{text}");
        }
    }
}
