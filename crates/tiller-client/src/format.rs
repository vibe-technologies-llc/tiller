use std::time::Duration;

use crate::{
    Clock, Day, Degrees,
    calendar::{time_of_day, time_with_seconds},
};

pub const UNKNOWN: &str = "–";
pub const OFF: &str = "off";

const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;
const MONTH: u64 = 30 * DAY;
const YEAR: u64 = 365 * DAY;

const HOURS_WITHOUT_MINUTES: u64 = 100 * HOUR;

const DAYS_NAMED: i64 = 6;

const THOUSAND: f64 = 1000.0;
const HUNDRED_METRES: f64 = 100_000.0;
const KILOMETRE: f64 = 1_000_000.0;
const SIZE_UNITS: [&str; 4] = ["kB", "MB", "GB", "TB"];

pub fn temperature(celsius: Option<f64>) -> String {
    Degrees::Celsius.temperature(celsius)
}

pub fn target(celsius: Option<f64>) -> String {
    Degrees::Celsius.target(celsius)
}

pub fn duration(span: Duration) -> String {
    let seconds = span.as_secs();

    match seconds {
        DAY.. => format!("{} d {:02} h", seconds / DAY, seconds % DAY / HOUR),
        HOUR.. => format!("{} h {:02} min", seconds / HOUR, seconds % HOUR / MINUTE),
        MINUTE.. => format!("{} min {:02} s", seconds / MINUTE, seconds % MINUTE),
        _ => format!("{seconds} s"),
    }
}

pub fn hours(span: Duration) -> String {
    let seconds = span.as_secs();

    match seconds {
        HOURS_WITHOUT_MINUTES.. => format!("{} h", (seconds + HOUR / 2) / HOUR),
        HOUR.. => format!("{} h {:02} min", seconds / HOUR, seconds % HOUR / MINUTE),
        _ => duration(span),
    }
}

pub fn time_left(span: Option<Duration>) -> String {
    span.map_or_else(|| UNKNOWN.to_owned(), duration)
}

pub fn position(millimetres: f64) -> String {
    fixed(millimetres, 2)
}

pub fn offset(millimetres: f64) -> String {
    let shown = fixed(millimetres, 3);
    let sign = if millimetres > 0.0 && shown != fixed(0.0, 3) {
        "+"
    } else {
        ""
    };

    format!("{sign}{shown} mm")
}

pub fn length(millimetres: f64) -> String {
    if millimetres.abs() < THOUSAND {
        with_unit(Some(millimetres), 1, "mm")
    } else {
        with_unit(Some(millimetres / THOUSAND), 2, "m")
    }
}

pub fn total_length(millimetres: f64) -> String {
    if millimetres >= KILOMETRE {
        with_unit(Some(millimetres / KILOMETRE), 2, "km")
    } else if millimetres >= HUNDRED_METRES {
        with_unit(Some(millimetres / THOUSAND), 0, "m")
    } else {
        length(millimetres)
    }
}

pub fn weight(grams: f64) -> String {
    if grams.abs() < THOUSAND {
        with_unit(Some(grams), 1, "g")
    } else {
        with_unit(Some(grams / THOUSAND), 2, "kg")
    }
}

pub fn size(bytes: u64) -> String {
    if bytes < 1000 {
        return format!("{bytes} B");
    }

    let mut scaled = bytes;
    let mut unit = 0;

    while scaled >= 1_000_000 && unit + 1 < SIZE_UNITS.len() {
        scaled /= 1000;
        unit += 1;
    }

    format!(
        "{}.{} {}",
        scaled / 1000,
        scaled % 1000 / 100,
        SIZE_UNITS[unit]
    )
}

pub fn sentence(words: &str) -> String {
    let mut characters = words.chars();
    let missing_stop = (!words.ends_with(['.', '!', '?'])).then_some('.');

    characters.next().map_or_else(String::new, |first| {
        first
            .to_uppercase()
            .chain(characters)
            .chain(missing_stop)
            .collect()
    })
}

pub fn percentage(fraction: f64) -> String {
    with_unit(Some(fraction * 100.0), 0, "%")
}

pub fn turns(a_minute: f64) -> String {
    with_unit(Some(a_minute), 0, "rpm")
}

pub fn progress(fraction: f64) -> String {
    let tenths = (fraction.clamp(0.0, 1.0) * THOUSAND + 1e-6).floor();

    with_unit(Some(tenths / 10.0), 1, "%")
}

pub fn whole_progress(fraction: f64) -> String {
    let whole = (fraction.clamp(0.0, 1.0) * 100.0 + 1e-6).floor();

    with_unit(Some(whole), 0, "%")
}

pub fn relative(moment: Duration, now: Duration) -> String {
    let past = now.checked_sub(moment);
    let distance = past.unwrap_or_else(|| moment.saturating_sub(now));

    match (rough(distance.as_secs()), past) {
        (Some(span), Some(_)) => format!("{span} ago"),
        (Some(span), None) => format!("in {span}"),
        (None, _) => "just now".to_owned(),
    }
}

pub fn clock(
    moment: Duration,
    now: Duration,
    clock: Clock,
    seconds_east: impl Fn(Duration) -> i32,
) -> String {
    let there = Day::of(moment, &seconds_east);
    let time = time_of_day(moment, clock, &seconds_east);

    match there.since(Day::of(now, seconds_east)) {
        0 => time,
        1 => format!("tomorrow {time}"),
        2..=DAYS_NAMED => format!("{} {time}", there.weekday()),
        _ => relative(moment, now),
    }
}

pub fn time_in_a_log(
    moment: Duration,
    today: Day,
    clock: Clock,
    seconds_east: impl Fn(Duration) -> i32,
) -> String {
    let there = Day::of(moment, &seconds_east);

    match there.since(today).abs() {
        0 => time_with_seconds(moment, clock, seconds_east),

        1..=DAYS_NAMED => format!(
            "{} {}",
            there.weekday(),
            time_of_day(moment, clock, seconds_east)
        ),

        _ => there.day_and_month(),
    }
}

fn rough(seconds: u64) -> Option<String> {
    let (count, unit) = match seconds {
        YEAR.. => (seconds / YEAR, "year"),
        MONTH.. => (seconds / MONTH, "month"),
        DAY.. => (seconds / DAY, "day"),
        HOUR.. => (seconds / HOUR, "hour"),
        MINUTE.. => (seconds / MINUTE, "minute"),
        _ => return None,
    };

    Some(counted(usize::try_from(count).unwrap_or(usize::MAX), unit))
}

pub fn counted(count: usize, thing: &str) -> String {
    let plural = if count == 1 { "" } else { "s" };

    format!("{count} {thing}{plural}")
}

pub(crate) fn with_unit(value: Option<f64>, decimals: usize, unit: &str) -> String {
    match value {
        Some(value) if value.is_finite() => format!("{} {unit}", fixed(value, decimals)),
        _ => UNKNOWN.to_owned(),
    }
}

pub(crate) fn fixed(value: f64, decimals: usize) -> String {
    if !value.is_finite() {
        return UNKNOWN.to_owned();
    }

    let text = format!("{value:.decimals$}");

    match text.strip_prefix('-') {
        Some(size) if size.chars().all(|digit| matches!(digit, '0' | '.')) => size.to_owned(),
        _ => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seconds(count: u64) -> Duration {
        Duration::from_secs(count)
    }

    #[test]
    fn temperatures_keep_one_decimal_and_a_target_of_zero_is_off() {
        assert_eq!(temperature(Some(214.96)), "215.0 °C");
        assert_eq!(temperature(Some(-0.04)), "0.0 °C");
        assert_eq!(temperature(None), "–");
        assert_eq!(temperature(Some(f64::NAN)), "–");
        assert_eq!(target(Some(215.0)), "215 °C");
        assert_eq!(target(Some(0.0)), "off");
    }

    #[test]
    fn durations_show_the_two_largest_units_and_the_smaller_one_in_two_digits() {
        let shown = [
            (9, "9 s"),
            (69, "1 min 09 s"),
            (3_900, "1 h 05 min"),
            (97_200, "1 d 03 h"),
        ];

        for (span, text) in shown {
            assert_eq!(duration(seconds(span)), text);
        }

        assert_eq!(time_left(None), "–");
        assert_eq!(total_length(99_500.0), "99.50 m");
        assert_eq!(total_length(978_400.0), "978 m");
        assert_eq!(total_length(2_222_300.0), "2.22 km");
        assert_eq!(hours(seconds(2_700)), "45 min 00 s");
        assert_eq!(hours(seconds(302_700)), "84 h 05 min");
        assert_eq!(hours(seconds(4_440_000)), "1233 h");
    }

    #[test]
    fn lengths_weights_and_sizes_change_unit_at_a_thousand() {
        assert_eq!(position(-0.001), "0.00");
        assert_eq!(offset(0.05), "+0.050 mm");
        assert_eq!(offset(-0.125), "-0.125 mm");
        assert_eq!(offset(0.0001), "0.000 mm");
        assert_eq!(length(215.04), "215.0 mm");
        assert_eq!(length(9_159.55), "9.16 m");
        assert_eq!(weight(27.32), "27.3 g");
        assert_eq!(weight(1_250.0), "1.25 kg");
        assert_eq!(size(512), "512 B");
        assert_eq!(size(1_000), "1.0 kB");
        assert_eq!(size(1_629_418), "1.6 MB");
        assert_eq!(size(31_900_000_000), "31.9 GB");
        assert_eq!(size(u64::MAX), "18446744.0 TB");
    }

    #[test]
    fn progress_reaches_a_hundred_only_at_the_end() {
        assert_eq!(percentage(1.2), "120 %");
        assert_eq!(turns(4_820.4), "4820 rpm");
        assert_eq!(progress(0.29), "29.0 %");
        assert_eq!(progress(0.9999), "99.9 %");
        assert_eq!(progress(1.0), "100.0 %");
        assert_eq!(progress(f64::NAN), "–");
        assert_eq!(whole_progress(0.29), "29 %");
        assert_eq!(whole_progress(0.999), "99 %");
        assert_eq!(whole_progress(1.0), "100 %");
    }

    #[test]
    fn moments_read_as_people_say_them() {
        let now = seconds(100 * DAY);
        let moments = [
            (100 * DAY, "just now"),
            (100 * DAY - MINUTE, "1 minute ago"),
            (100 * DAY - 5 * HOUR, "5 hours ago"),
            (97 * DAY, "3 days ago"),
            (35 * DAY, "2 months ago"),
            (100 * DAY + 20, "just now"),
            (100 * DAY + 2 * HOUR, "in 2 hours"),
        ];

        for (moment, text) in moments {
            assert_eq!(relative(seconds(moment), now), text);
        }
    }

    #[test]
    fn a_time_of_day_is_the_one_on_the_wall_and_names_a_later_day() {
        let two_hours_east = |_| 7_200;
        let noon_on_a_thursday = seconds(7 * DAY + 10 * HOUR);

        let after = |span| {
            clock(
                noon_on_a_thursday + seconds(span),
                noon_on_a_thursday,
                Clock::default(),
                two_hours_east,
            )
        };

        assert_eq!(after(35 * MINUTE + 20), "12:35");
        assert_eq!(after(12 * HOUR), "tomorrow 00:00");
        assert_eq!(after(2 * DAY), "Sat 12:00");
        assert_eq!(after(9 * DAY), "in 9 days");
        assert_eq!(
            clock(seconds(0), seconds(0), Clock::default(), |_| -3_600),
            "23:00"
        );
    }

    #[test]
    fn a_moment_in_a_log_has_seconds_today_and_names_another_day() {
        let two_hours_east = |_| 7_200;
        let noon_on_a_thursday = 21 * DAY + 10 * HOUR;

        let today = Day::of(seconds(noon_on_a_thursday), two_hours_east);

        let shown = |span| {
            time_in_a_log(
                seconds(noon_on_a_thursday - span),
                today,
                Clock::default(),
                two_hours_east,
            )
        };

        assert_eq!(shown(5), "11:59:55");
        assert_eq!(shown(DAY), "Wed 12:00");
        assert_eq!(shown(6 * DAY), "Fri 12:00");
        assert_eq!(shown(7 * DAY), "15 Jan");
    }

    #[test]
    fn a_problem_reads_as_a_sentence() {
        assert_eq!(
            sentence("the server fell silent"),
            "The server fell silent."
        );
        assert_eq!(sentence("cannot open it."), "Cannot open it.");
        assert_eq!(sentence(""), "");
    }
}
