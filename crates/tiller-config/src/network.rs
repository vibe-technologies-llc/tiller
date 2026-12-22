use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use serde::{Deserialize, Serialize};

use crate::ConfigError;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct Network {
    first: IpAddr,
    prefix: u32,
}

impl Network {
    pub fn contains(&self, address: IpAddr) -> bool {
        match (self.first, address.to_canonical()) {
            (IpAddr::V4(first), IpAddr::V4(address)) => {
                masked_v4(address, self.prefix) == first.to_bits()
            }

            (IpAddr::V6(first), IpAddr::V6(address)) => {
                masked_v6(address, self.prefix) == first.to_bits()
            }

            _ => false,
        }
    }

    pub(crate) fn this_machine() -> Vec<Self> {
        vec![
            Self::v4(Ipv4Addr::new(127, 0, 0, 0), 8),
            Self::v6(Ipv6Addr::LOCALHOST, 128),
        ]
    }

    pub(crate) fn at_home() -> Vec<Self> {
        let mut networks = Self::this_machine();

        networks.extend([
            Self::v4(Ipv4Addr::new(10, 0, 0, 0), 8),
            Self::v4(Ipv4Addr::new(169, 254, 0, 0), 16),
            Self::v4(Ipv4Addr::new(172, 16, 0, 0), 12),
            Self::v4(Ipv4Addr::new(192, 168, 0, 0), 16),
            Self::v6(Ipv6Addr::new(0xfe80, 0, 0, 0, 0, 0, 0, 0), 10),
            Self::v6(Ipv6Addr::new(0xfc00, 0, 0, 0, 0, 0, 0, 0), 7),
        ]);
        networks
    }

    fn v4(first: Ipv4Addr, prefix: u32) -> Self {
        Self {
            first: first.into(),
            prefix,
        }
    }

    fn v6(first: Ipv6Addr, prefix: u32) -> Self {
        Self {
            first: first.into(),
            prefix,
        }
    }

    fn parse(text: &str) -> Option<Self> {
        let (address, prefix) = match text.split_once('/') {
            Some((address, prefix)) => (address, Some(prefix.parse().ok()?)),
            None => (text, None),
        };

        let first: IpAddr = address.parse().ok()?;
        let longest = if first.is_ipv4() { 32 } else { 128 };

        let network = Self {
            first,
            prefix: prefix.unwrap_or(longest),
        };

        (network.prefix <= longest && network.contains(first)).then_some(network)
    }
}

fn masked_v4(address: Ipv4Addr, prefix: u32) -> u32 {
    address.to_bits() & u32::MAX.checked_shl(32 - prefix).unwrap_or(0)
}

fn masked_v6(address: Ipv6Addr, prefix: u32) -> u128 {
    address.to_bits() & u128::MAX.checked_shl(128 - prefix).unwrap_or(0)
}

impl TryFrom<String> for Network {
    type Error = ConfigError;

    fn try_from(network: String) -> Result<Self, Self::Error> {
        Self::parse(network.trim()).ok_or(ConfigError::Network { network })
    }
}

impl From<Network> for String {
    fn from(network: Network) -> Self {
        format!("{}/{}", network.first, network.prefix)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn network(text: &str) -> Network {
        Network::try_from(text.to_owned()).unwrap()
    }

    fn address(text: &str) -> IpAddr {
        text.parse().unwrap()
    }

    #[test]
    fn a_network_holds_its_own_addresses_and_no_others() {
        for (range, inside, outside) in [
            ("192.168.1.0/24", "192.168.1.254", "192.168.2.1"),
            ("192.168.1.30", "192.168.1.30", "192.168.1.31"),
            ("172.16.0.0/12", "172.31.255.255", "172.32.0.0"),
            ("fe80::/10", "febf::1", "fec0::1"),
            ("::1", "::1", "::2"),
            ("10.0.0.0/8", "::ffff:10.1.2.3", "::10.1.2.3"),
        ] {
            assert!(network(range).contains(address(inside)), "{range}");
            assert!(!network(range).contains(address(outside)), "{range}");
        }

        assert!(network("0.0.0.0/0").contains(address("8.8.8.8")));
        assert!(!network("0.0.0.0/0").contains(address("2001:db8::1")));
        assert!(network("::/0").contains(address("2001:db8::1")));
    }

    #[test]
    fn what_is_no_network_is_refused() {
        for text in [
            "",
            "printer.lan",
            "192.168.1.7/24",
            "192.168.1.0/33",
            "192.168.1.0/-1",
            "192.168.1.0/",
            "::1/129",
            "::ffff:10.0.0.0/104",
        ] {
            assert!(Network::try_from(text.to_owned()).is_err(), "{text}");
        }
    }

    #[test]
    fn a_home_is_trusted_and_the_internet_is_not() {
        let trusted = |text| {
            Network::at_home()
                .iter()
                .any(|network| network.contains(address(text)))
        };

        for text in [
            "127.0.0.1",
            "10.1.1.1",
            "169.254.7.7",
            "172.20.0.5",
            "192.168.178.20",
            "::1",
            "fe80::1",
            "fd12:3456::1",
        ] {
            assert!(trusted(text), "{text}");
        }

        for text in ["8.8.8.8", "100.64.0.1", "172.32.0.1", "2001:db8::1", "::"] {
            assert!(!trusted(text), "{text}");
        }
    }
}
