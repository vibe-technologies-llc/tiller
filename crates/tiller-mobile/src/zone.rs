use std::time::Duration;

use crate::MobileError;

const FARTHEST_FROM_UTC: i32 = 18 * 60 * 60;
const FARTHEST_MOMENT: i64 = 253_402_300_799;

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ZoneChange {
    pub since_epoch_seconds: i64,
    pub offset_seconds: i32,
}

#[derive(Debug, Default)]
pub struct Zone(Vec<ZoneChange>);

impl Zone {
    pub fn of(mut changes: Vec<ZoneChange>) -> Result<Self, MobileError> {
        let out_of_reason = changes.iter().find(|change| {
            change.offset_seconds.unsigned_abs() > FARTHEST_FROM_UTC.unsigned_abs()
                || change.since_epoch_seconds.unsigned_abs() > FARTHEST_MOMENT.unsigned_abs()
        });

        if let Some(&ZoneChange {
            since_epoch_seconds,
            offset_seconds,
        }) = out_of_reason
        {
            return Err(MobileError::ZoneOutOfReason {
                since_epoch_seconds,
                offset_seconds,
            });
        }

        changes.sort_by_key(|change| change.since_epoch_seconds);

        Ok(Self(changes))
    }

    pub fn seconds_east(&self, at: Duration) -> i32 {
        let at = i64::try_from(at.as_secs()).unwrap_or(i64::MAX);
        let begun = self
            .0
            .partition_point(|change| change.since_epoch_seconds <= at);

        self.0
            .get(begun.saturating_sub(1))
            .map_or(0, |change| change.offset_seconds)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(since_epoch_seconds: i64, offset_seconds: i32) -> ZoneChange {
        ZoneChange {
            since_epoch_seconds,
            offset_seconds,
        }
    }

    #[test]
    fn a_moment_has_the_offset_of_the_last_change_before_it() {
        let zone = Zone::of(vec![change(200, 7200), change(100, 3600)]).unwrap();

        let east = [0, 100, 199, 200, 900].map(|at| zone.seconds_east(Duration::from_secs(at)));

        assert_eq!(east, [3600, 3600, 3600, 7200, 7200]);
        assert_eq!(Zone::default().seconds_east(Duration::from_secs(150)), 0);
    }

    #[test]
    fn a_zone_that_cannot_be_is_refused() {
        for impossible in [change(0, 70_000), change(0, i32::MIN), change(i64::MIN, 0)] {
            assert!(matches!(
                Zone::of(vec![impossible]),
                Err(MobileError::ZoneOutOfReason { .. })
            ));
        }
    }
}
