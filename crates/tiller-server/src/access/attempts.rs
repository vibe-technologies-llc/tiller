use std::{
    collections::HashMap,
    net::{IpAddr, Ipv6Addr},
    time::{Duration, Instant},
};

const WITHOUT_A_PAUSE: u32 = 5;
const LONGEST_PAUSE: Duration = Duration::from_secs(30);
const FORGOTTEN_AFTER: Duration = Duration::from_mins(15);
const MOST_REMEMBERED: usize = 1024;

const HOST_BITS_OF_IPV6: u32 = 64;

#[derive(Clone, Copy, Debug)]
struct Failures {
    count: u32,
    last: Instant,
    paused_until: Instant,
}

#[derive(Debug, Default)]
pub struct Attempts(HashMap<IpAddr, Failures>);

impl Attempts {
    pub fn begin(&mut self, address: IpAddr, now: Instant) -> Result<(), Duration> {
        self.make_room(now);

        let failures = self.0.entry(household(address)).or_insert(Failures {
            count: 0,
            last: now,
            paused_until: now,
        });

        let left = failures.paused_until.saturating_duration_since(now);

        if !left.is_zero() {
            return Err(left);
        }

        failures.count = failures.count.saturating_add(1);
        failures.last = now;
        failures.paused_until = now + pause_after(failures.count);

        Ok(())
    }

    pub fn succeeded(&mut self, address: IpAddr) {
        self.0.remove(&household(address));
    }

    fn make_room(&mut self, now: Instant) {
        self.0
            .retain(|_, failures| now.saturating_duration_since(failures.last) < FORGOTTEN_AFTER);

        if self.0.len() >= MOST_REMEMBERED
            && let Some(oldest) = self
                .0
                .iter()
                .min_by_key(|(_, failures)| failures.last)
                .map(|(address, _)| *address)
        {
            self.0.remove(&oldest);
        }
    }
}

fn pause_after(count: u32) -> Duration {
    match count.checked_sub(WITHOUT_A_PAUSE + 1) {
        Some(doublings) => {
            Duration::from_secs(1_u64.checked_shl(doublings).unwrap_or(u64::MAX)).min(LONGEST_PAUSE)
        }

        None => Duration::ZERO,
    }
}

pub(super) fn household(address: IpAddr) -> IpAddr {
    match address {
        IpAddr::V4(_) => address,

        IpAddr::V6(address) => {
            Ipv6Addr::from_bits(address.to_bits() >> HOST_BITS_OF_IPV6 << HOST_BITS_OF_IPV6).into()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: Duration = Duration::from_secs(1);

    fn address(text: &str) -> IpAddr {
        text.parse().unwrap()
    }

    fn fail_until_paused(attempts: &mut Attempts, address: IpAddr, now: Instant) {
        for _ in 0..=WITHOUT_A_PAUSE {
            attempts.begin(address, now).unwrap();
        }
    }

    #[test]
    fn failures_make_an_address_wait_longer_and_longer_up_to_a_bound() {
        let mut attempts = Attempts::default();
        let guesser = address("203.0.113.7");
        let mut now = Instant::now();

        fail_until_paused(&mut attempts, guesser, now);

        for seconds in [1, 2, 4, 8, 16, 30, 30, 30] {
            let pause = SECOND * seconds;

            assert_eq!(attempts.begin(guesser, now), Err(pause));

            now += pause;

            assert_eq!(attempts.begin(guesser, now), Ok(()));
        }
    }

    #[test]
    fn another_address_is_not_slowed_by_a_guesser() {
        let mut attempts = Attempts::default();
        let now = Instant::now();

        fail_until_paused(&mut attempts, address("203.0.113.7"), now);
        fail_until_paused(&mut attempts, address("2001:db8:1::1"), now);

        assert!(attempts.begin(address("203.0.113.8"), now).is_ok());
        assert!(attempts.begin(address("2001:db8:2::1"), now).is_ok());
        assert!(attempts.begin(address("2001:db8:1::2"), now).is_err());
    }

    #[test]
    fn success_and_time_wipe_the_slate() {
        let mut attempts = Attempts::default();
        let owner = address("192.168.1.7");
        let now = Instant::now();

        fail_until_paused(&mut attempts, owner, now);
        attempts.succeeded(owner);
        fail_until_paused(&mut attempts, owner, now);

        assert!(attempts.begin(owner, now).is_err());

        fail_until_paused(&mut attempts, owner, now + FORGOTTEN_AFTER);
    }

    #[test]
    fn many_addresses_do_not_fill_the_memory() {
        let mut attempts = Attempts::default();
        let now = Instant::now();

        for index in 0..5000_u32 {
            attempts
                .begin(std::net::Ipv4Addr::from_bits(index).into(), now)
                .unwrap();
        }

        assert_eq!(attempts.0.len(), MOST_REMEMBERED);
    }
}
