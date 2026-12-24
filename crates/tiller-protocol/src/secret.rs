use std::fmt::{self, Debug, Formatter};

use serde::{Deserialize, Deserializer, Serialize, de::Error as _};
use subtle::ConstantTimeEq as _;

#[derive(Clone, Serialize)]
#[serde(transparent)]
pub struct Secret(String);

impl Secret {
    pub fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    pub fn reveal(&self) -> &str {
        &self.0
    }
}

impl PartialEq for Secret {
    fn eq(&self, other: &Self) -> bool {
        self.0.as_bytes().ct_eq(other.0.as_bytes()).into()
    }
}

impl Eq for Secret {}

impl Debug for Secret {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Secret")
    }
}

impl<'de> Deserialize<'de> for Secret {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer)
            .map(Self)
            .map_err(|_| D::Error::custom("a password, a key or a token has to be text"))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_secret_travels_as_plain_text_and_is_never_printed() {
        let secret: Secret = serde_json::from_value(json!("hunter2")).unwrap();
        let refused = serde_json::from_value::<Secret>(json!(["hunter2"])).unwrap_err();

        assert_eq!(secret.reveal(), "hunter2");
        assert_eq!(serde_json::to_value(&secret).unwrap(), "hunter2");
        assert!(!format!("{secret:?}").contains("hunter2"));
        assert!(!format!("{refused:?} {refused}").contains("hunter2"));
    }
}
