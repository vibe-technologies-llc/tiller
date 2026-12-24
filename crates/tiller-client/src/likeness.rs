use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use tiller_protocol::calls::machine::SystemInfo;

const NO_HARDWARE: &str = "00:00:00:00:00:00";

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct Likeness {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hostname: Option<String>,
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub hardware: BTreeSet<String>,
}

impl Likeness {
    pub fn is_unknown(&self) -> bool {
        self.hostname.is_none() && self.hardware.is_empty()
    }

    pub fn may_be(&self, other: &Self) -> bool {
        if !self.hardware.is_empty() && !other.hardware.is_empty() {
            return !self.hardware.is_disjoint(&other.hardware);
        }

        match (&self.hostname, &other.hostname) {
            (Some(ours), Some(theirs)) => ours.eq_ignore_ascii_case(theirs),
            _ => true,
        }
    }

    pub(crate) fn shows(&self, known: &Self) -> bool {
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
        }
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
