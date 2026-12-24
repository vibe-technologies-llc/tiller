use std::time::{Duration, SystemTime, UNIX_EPOCH};

use jiff::{Timestamp, tz::TimeZone};

pub fn since_the_epoch() -> Duration {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
}

pub fn seconds_east(moment: Duration) -> i32 {
    let there = i64::try_from(moment.as_secs())
        .ok()
        .and_then(|seconds| Timestamp::from_second(seconds).ok())
        .unwrap_or_default();

    TimeZone::system().to_offset(there).seconds()
}

pub fn written_out(moment: Duration) -> Option<String> {
    let there = i64::try_from(moment.as_secs())
        .ok()
        .and_then(|seconds| Timestamp::from_second(seconds).ok())?;

    Some(
        there
            .to_zoned_datetime(TimeZone::system())
            .strftime("%Y-%m-%dT%H:%M:%S%:z")
            .to_string(),
    )
}

pub fn day_of(moment: Duration) -> Option<String> {
    let there = i64::try_from(moment.as_secs())
        .ok()
        .and_then(|seconds| Timestamp::from_second(seconds).ok())?;

    Some(
        there
            .to_zoned_datetime(TimeZone::system())
            .strftime("%-d %B %Y")
            .to_string(),
    )
}
