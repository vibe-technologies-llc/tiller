use std::fmt::{self, Display, Formatter};

use crate::StoreError;

const LONGEST_NAMESPACE: usize = 255;
const LONGEST_KEY: usize = 4096;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Namespace(String);

impl Namespace {
    pub fn parse(name: &str) -> Result<Self, StoreError> {
        if name.is_empty() {
            return Err(StoreError::NamespaceUnnamed);
        }

        if name.len() > LONGEST_NAMESPACE {
            return Err(StoreError::NamespaceTooLong {
                limit: LONGEST_NAMESPACE,
            });
        }

        Ok(Self(name.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Display for Namespace {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyPath {
    record: String,
    below: Vec<String>,
}

impl KeyPath {
    pub fn dotted(key: &str) -> Result<Self, StoreError> {
        if key.len() > LONGEST_KEY {
            return Err(StoreError::KeyTooLong { limit: LONGEST_KEY });
        }

        Self::of(key.split('.').map(str::to_owned).collect())
    }

    pub fn listed(parts: Vec<String>) -> Result<Self, StoreError> {
        let separators = parts.len().saturating_sub(1);
        let bytes = parts.iter().map(String::len).sum::<usize>() + separators;

        if bytes > LONGEST_KEY {
            return Err(StoreError::KeyTooLong { limit: LONGEST_KEY });
        }

        Self::of(parts)
    }

    fn of(parts: Vec<String>) -> Result<Self, StoreError> {
        if parts.iter().any(String::is_empty) {
            return Err(StoreError::InvalidKey(parts.join(".")));
        }

        let mut parts = parts.into_iter();

        match parts.next() {
            Some(record) => Ok(Self {
                record,
                below: parts.collect(),
            }),

            None => Err(StoreError::InvalidKey(String::new())),
        }
    }

    pub fn record(&self) -> &str {
        &self.record
    }

    pub fn below(&self) -> &[String] {
        &self.below
    }

    pub(crate) fn down_to(&self, depth: usize) -> String {
        let below = self.below.iter().take(depth).map(String::as_str);

        [self.record.as_str()]
            .into_iter()
            .chain(below)
            .collect::<Vec<_>>()
            .join(".")
    }
}

impl Display for KeyPath {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.down_to(self.below.len()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listed(parts: &[&str]) -> Result<KeyPath, StoreError> {
        KeyPath::listed(parts.iter().map(|&part| part.to_owned()).collect())
    }

    #[test]
    fn a_dotted_key_and_a_list_name_the_same_field() {
        let dotted = KeyPath::dotted("settings.console.enabled").unwrap();

        assert_eq!(dotted, listed(&["settings", "console", "enabled"]).unwrap());
        assert_eq!(dotted.record(), "settings");
        assert_eq!(dotted.below(), ["console", "enabled"]);
        assert_eq!(dotted.to_string(), "settings.console.enabled");
    }

    #[test]
    fn a_list_may_name_a_field_with_a_dot_in_it() {
        let key = listed(&["benchy.gcode", "notes"]).unwrap();

        assert_eq!(key.record(), "benchy.gcode");
        assert_eq!(key.below(), ["notes"]);
    }

    #[test]
    fn a_key_with_an_empty_part_is_refused() {
        for key in ["", ".", "a.", ".a", "a..b"] {
            assert!(
                matches!(KeyPath::dotted(key), Err(StoreError::InvalidKey(named)) if named == key),
                "{key:?}"
            );
        }

        assert!(matches!(listed(&[]), Err(StoreError::InvalidKey(_))));
        assert!(matches!(listed(&["a", ""]), Err(StoreError::InvalidKey(_))));
    }

    #[test]
    fn what_is_too_long_is_refused_without_being_repeated() {
        let empty_parts = vec![String::new(); LONGEST_KEY + 2];

        assert!(matches!(
            KeyPath::dotted(&"a".repeat(LONGEST_KEY + 1)),
            Err(StoreError::KeyTooLong { .. })
        ));
        assert!(matches!(
            KeyPath::listed(empty_parts),
            Err(StoreError::KeyTooLong { .. })
        ));
        assert!(matches!(
            Namespace::parse(&"a".repeat(LONGEST_NAMESPACE + 1)),
            Err(StoreError::NamespaceTooLong { .. })
        ));
    }

    #[test]
    fn a_namespace_needs_a_name_and_may_be_any_text() {
        assert!(matches!(
            Namespace::parse(""),
            Err(StoreError::NamespaceUnnamed)
        ));

        for name in ["../x", "a\0b", "Drucker №1", " "] {
            assert_eq!(Namespace::parse(name).unwrap().as_str(), name);
        }
    }
}
