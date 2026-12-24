use std::{collections::BTreeSet, ops::Not};

use serde::{Deserialize, Serialize};
use tiller_protocol::calls::machine::SystemInfo;

const NO_HARDWARE: &str = "00:00:00:00:00:00";

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct Likeness {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hostname: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub public_key: Option<String>,
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub hardware: BTreeSet<String>,
    #[serde(skip_serializing_if = "Not::not")]
    pub needs_no_key: bool,
}

impl Likeness {
    pub fn to_be_kept(&self) -> Option<String> {
        serde_json::to_string(self).ok()
    }

    pub fn from_what_was_kept(text: &str) -> Option<Self> {
        serde_json::from_str(text).ok()
    }

    pub fn follow(&mut self, seen: &Self) -> bool {
        if !self.is_unknown() && !seen.shows(self) {
            return false;
        }

        if seen.hostname.is_some() {
            self.hostname.clone_from(&seen.hostname);
        }

        if !seen.hardware.is_empty() {
            self.hardware.clone_from(&seen.hardware);
        }

        self.public_key.clone_from(&seen.public_key);
        self.needs_no_key = seen.needs_no_key;
        true
    }

    pub fn is_unknown(&self) -> bool {
        self.public_key.is_none() && self.has_no_name_or_cards()
    }

    pub(crate) fn has_no_name_or_cards(&self) -> bool {
        self.hostname.is_none() && self.hardware.is_empty()
    }

    pub fn may_be(&self, other: &Self) -> bool {
        if self.public_key.is_some() {
            return self.public_key == other.public_key;
        }

        if !self.hardware.is_empty() && !other.hardware.is_empty() {
            return !self.hardware.is_disjoint(&other.hardware);
        }

        match (&self.hostname, &other.hostname) {
            (Some(ours), Some(theirs)) => ours.eq_ignore_ascii_case(theirs),
            _ => true,
        }
    }

    pub(crate) fn shows(&self, known: &Self) -> bool {
        if known.public_key.is_some() {
            return self.public_key == known.public_key;
        }

        if !self.hardware.is_empty() && !known.hardware.is_empty() {
            return !self.hardware.is_disjoint(&known.hardware);
        }

        self.hostname
            .as_ref()
            .zip(known.hostname.as_ref())
            .is_some_and(|(seen, ours)| seen.eq_ignore_ascii_case(ours))
    }

    pub(crate) fn hardware_of(system: &SystemInfo) -> BTreeSet<String> {
        system
            .network
            .iter()
            .filter(|(name, _)| is_built_in(name))
            .map(|(_, interface)| interface.mac_address.trim().to_ascii_lowercase())
            .filter(|address| !address.is_empty() && address != NO_HARDWARE)
            .collect()
    }
}

pub(crate) fn is_built_in(interface: &str) -> bool {
    ["en", "eth", "wl"]
        .iter()
        .any(|prefix| interface.starts_with(prefix))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn likeness(hostname: Option<&str>, hardware: &[&str]) -> Likeness {
        Likeness {
            hostname: hostname.map(str::to_owned),
            hardware: hardware.iter().map(ToString::to_string).collect(),
            public_key: None,
            needs_no_key: false,
        }
    }

    #[test]
    fn a_likeness_drifts_piece_by_piece_and_never_jumps_to_another_printer() {
        let mut known = likeness(Some("voron"), &["b8:27:eb:00:00:01", "b8:27:eb:00:00:02"]);
        let with_a_new_card = likeness(Some("voron"), &["b8:27:eb:00:00:02", "b8:27:eb:00:00:03"]);
        let renamed = likeness(Some("trident"), &["b8:27:eb:00:00:03"]);
        let another = likeness(Some("trident"), &["dc:a6:32:00:00:09"]);

        assert!(known.follow(&with_a_new_card));
        assert_eq!(known, with_a_new_card);
        assert!(known.follow(&renamed));
        assert!(!known.follow(&another));
        assert_eq!(known, renamed);
    }

    #[test]
    fn what_a_printer_does_not_tell_this_time_stays_known() {
        let mut known = likeness(Some("voron"), &["b8:27:eb:00:00:01"]);

        assert!(known.follow(&likeness(Some("voron"), &[])));
        assert!(known.follow(&likeness(None, &["b8:27:eb:00:00:01"])));
        assert_eq!(known, likeness(Some("voron"), &["b8:27:eb:00:00:01"]));
        assert!(!known.follow(&Likeness::default()));
    }

    #[test]
    fn a_likeness_that_was_kept_is_read_back_the_same_also_an_older_one() {
        let known = Likeness {
            needs_no_key: true,
            ..likeness(Some("voron"), &["b8:27:eb:00:00:01"])
        };
        let older = r#"{"hostname":"voron"}"#;

        assert_eq!(
            Likeness::from_what_was_kept(&known.to_be_kept().unwrap()),
            Some(known)
        );
        assert_eq!(
            Likeness::from_what_was_kept(older),
            Some(likeness(Some("voron"), &[]))
        );
        assert_eq!(Likeness::from_what_was_kept("voron"), None);
    }

    #[test]
    fn a_known_signing_key_is_never_forgotten_by_following_a_likeness() {
        let older = likeness(Some("voron"), &["d8:3a:dd:00:00:01"]);
        let mut known = Likeness {
            public_key: Some("ours".to_owned()),
            ..older.clone()
        };
        let other = Likeness {
            public_key: Some("another".to_owned()),
            ..older.clone()
        };
        let renamed = Likeness {
            public_key: known.public_key.clone(),
            ..likeness(Some("shed"), &["dc:a6:32:00:00:09"])
        };

        assert!(!known.follow(&older));
        assert!(!known.follow(&other));
        assert!(known.follow(&renamed));
        assert_eq!(known, renamed);
        assert_eq!(
            Likeness::from_what_was_kept(&known.to_be_kept().unwrap()),
            Some(known)
        );
    }

    #[test]
    fn a_shared_piece_of_hardware_counts_for_more_than_a_name() {
        let ours = likeness(
            Some("mainsailos"),
            &["b8:27:eb:00:00:01", "b8:27:eb:00:00:02"],
        );
        let renamed = likeness(Some("voron"), &["b8:27:eb:00:00:02"]);
        let a_friends = likeness(Some("mainsailos"), &["dc:a6:32:00:00:09"]);

        assert!(ours.may_be(&renamed));
        assert!(!ours.may_be(&a_friends));
    }

    #[test]
    fn without_hardware_the_name_decides_and_without_either_nothing_speaks_against_it() {
        let ours = likeness(Some("voron"), &["b8:27:eb:00:00:01"]);

        assert!(ours.may_be(&likeness(Some("VORON"), &[])));
        assert!(!ours.may_be(&likeness(Some("ender"), &[])));
        assert!(ours.may_be(&Likeness::default()));
        assert!(likeness(Some("VORON"), &[]).shows(&ours));
        assert!(!Likeness::default().shows(&ours));
        assert!(!ours.shows(&Likeness::default()));
    }
}
