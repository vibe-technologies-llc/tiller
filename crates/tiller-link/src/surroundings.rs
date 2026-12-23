use std::{
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket},
    time::Duration,
};

use tokio::time::sleep;

use crate::shared::{Shared, moment};

const NOBODYS_ADDRESSES: [IpAddr; 2] = [
    IpAddr::V4(Ipv4Addr::new(192, 0, 2, 1)),
    IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1)),
];
const DISCARD: u16 = 9;
const SLEPT_IF_LATE_BY: Duration = Duration::from_secs(10);

pub async fn mind_the_surroundings(shared: &Shared, every: Duration) {
    let mut before = (own_addresses(), moment());

    loop {
        sleep(every).await;

        let now = (own_addresses(), moment());

        if now.0 != before.0 || has_slept(before.1, now.1, every) {
            shared.doubt();
        }

        before = now;
    }
}

fn has_slept(before: Duration, now: Duration, every: Duration) -> bool {
    now.saturating_sub(before) > every + SLEPT_IF_LATE_BY
}

fn own_addresses() -> [Option<IpAddr>; 2] {
    NOBODYS_ADDRESSES.map(own_address_towards)
}

fn own_address_towards(there: IpAddr) -> Option<IpAddr> {
    let anywhere: IpAddr = match there {
        IpAddr::V4(_) => Ipv4Addr::UNSPECIFIED.into(),
        IpAddr::V6(_) => Ipv6Addr::UNSPECIFIED.into(),
    };

    let nothing_is_sent = UdpSocket::bind(SocketAddr::new(anywhere, 0)).ok()?;

    nothing_is_sent
        .connect(SocketAddr::new(there, DISCARD))
        .ok()?;
    nothing_is_sent.local_addr().ok().map(|own| own.ip())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_look_that_comes_far_too_late_means_the_computer_slept() {
        let every = Duration::from_secs(5);
        let before = Duration::from_secs(100);

        assert!(!has_slept(before, before + every, every));
        assert!(!has_slept(before, before + Duration::from_secs(12), every));
        assert!(has_slept(before, before + Duration::from_hours(8), every));
        assert!(!has_slept(before, Duration::ZERO, every));
    }
}
