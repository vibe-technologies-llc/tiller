use serde::{Deserialize, Serialize};

use crate::ConfigError;

const SUFFIX: &str = ".service";
const SIGNS_BESIDE_LETTERS_AND_DIGITS: &str = "-_.@:\\";

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct ServiceName(String);

impl ServiceName {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for ServiceName {
    type Error = ConfigError;

    fn try_from(written: String) -> Result<Self, Self::Error> {
        let name = written.strip_suffix(SUFFIX).unwrap_or(&written);
        let fits = |sign: char| {
            sign.is_ascii_alphanumeric() || SIGNS_BESIDE_LETTERS_AND_DIGITS.contains(sign)
        };

        if !name.is_empty() && name.chars().all(fits) {
            Ok(Self(name.to_owned()))
        } else {
            Err(ConfigError::ServiceName { name: written })
        }
    }
}

impl From<ServiceName> for String {
    fn from(name: ServiceName) -> Self {
        name.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_service_is_named_with_or_without_its_ending() {
        for (written, name) in [
            ("KlipperScreen", "KlipperScreen"),
            ("KlipperScreen.service", "KlipperScreen"),
            ("getty@tty1", "getty@tty1"),
        ] {
            let read = ServiceName::try_from(written.to_owned()).unwrap();

            assert_eq!(read.as_str(), name);
        }
    }

    #[test]
    fn what_cannot_name_a_unit_is_refused() {
        for written in ["", ".service", "klipper*", "a b", "../sshd", "-H\n", "ä"] {
            assert!(
                ServiceName::try_from(written.to_owned()).is_err(),
                "{written:?}"
            );
        }
    }
}
