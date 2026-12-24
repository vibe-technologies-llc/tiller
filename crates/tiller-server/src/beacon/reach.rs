use std::net::{IpAddr, SocketAddr};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Announcing {
    #[default]
    Nowhere,
    TheNetwork,
    OnlyThisComputer {
        port: u16,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    EveryNetwork { has_ipv6: bool },
    TheNetworkOf(IpAddr),
    OnlyThisComputer { port: u16 },
}

impl Reach {
    pub fn of(announcing: Announcing, listening: SocketAddr) -> Option<Self> {
        let address = listening.ip().to_canonical();

        match announcing {
            Announcing::Nowhere => None,
            Announcing::OnlyThisComputer { port } => Some(Self::OnlyThisComputer { port }),
            Announcing::TheNetwork if address.is_loopback() => None,

            Announcing::TheNetwork if address.is_unspecified() => Some(Self::EveryNetwork {
                has_ipv6: address.is_ipv6(),
            }),

            Announcing::TheNetwork => Some(Self::TheNetworkOf(address)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reach(address: &str) -> Option<Reach> {
        Reach::of(Announcing::TheNetwork, address.parse().unwrap())
    }

    #[test]
    fn what_only_this_computer_can_reach_is_not_announced() {
        for address in ["127.0.0.1:7125", "[::1]:7125", "[::ffff:127.0.0.1]:7125"] {
            assert_eq!(reach(address), None, "{address}");
        }
    }

    #[test]
    fn a_printer_is_announced_where_it_listens() {
        assert_eq!(
            reach("[::]:7125"),
            Some(Reach::EveryNetwork { has_ipv6: true })
        );
        assert_eq!(
            reach("0.0.0.0:7125"),
            Some(Reach::EveryNetwork { has_ipv6: false })
        );
        assert_eq!(
            reach("192.168.1.10:7125"),
            Some(Reach::TheNetworkOf("192.168.1.10".parse().unwrap()))
        );
    }

    #[test]
    fn a_host_that_was_not_told_to_announces_nothing() {
        assert_eq!(
            Reach::of(Announcing::default(), "[::]:7125".parse().unwrap()),
            None
        );
    }
}
