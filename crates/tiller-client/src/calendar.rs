use std::time::Duration;

use crate::{Clock, FirstDay, prints::Reach};

const SECONDS_A_DAY: i64 = 86_400;
const DAYS_A_WEEK: i64 = 7;
const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const THE_EPOCH_WAS_A_THURSDAY: i64 = 3;
const DAYS_IN_FOUR_CENTURIES: i64 = 146_097;
const FROM_A_MARCH_FIRST_TO_THE_EPOCH: i64 = 719_468;

const SLACK_FOR_ANY_TIME_ZONE: Duration = Duration::from_hours(48);

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct Day(i64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Date {
    year: i64,
    month: i64,
    day: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Grain {
    Day,
    Week,
    Month,
    Year,
}

#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq)]
pub enum Span {
    Week,
    Month,
    Year,
    #[default]
    All,
}

impl Day {
    pub fn of(moment: Duration, seconds_east: impl Fn(Duration) -> i32) -> Self {
        Self(local_seconds(moment, seconds_east).div_euclid(SECONDS_A_DAY))
    }

    pub(crate) fn plus(self, days: i64) -> Self {
        Self(self.0 + days)
    }

    pub(crate) fn since(self, earlier: Self) -> i64 {
        self.0 - earlier.0
    }

    pub(crate) fn weekday(self) -> &'static str {
        WEEKDAYS[place_in(self.days_into_the_week())]
    }

    pub(crate) fn in_words(self, today: Self) -> String {
        let date = self.date();
        let year = date.year_unless_it_is(today.date().year);

        format!(
            "{} {} {}{year}",
            self.weekday(),
            date.day,
            date.month_name()
        )
    }

    pub(crate) fn day_and_month(self) -> String {
        let date = self.date();

        format!("{} {}", date.day, date.month_name())
    }

    fn days_into_the_week(self) -> i64 {
        (self.0 + THE_EPOCH_WAS_A_THURSDAY).rem_euclid(DAYS_A_WEEK)
    }

    fn days_into_a_week_from(self, first: FirstDay) -> i64 {
        (self.days_into_the_week() - first.days_after_monday()).rem_euclid(DAYS_A_WEEK)
    }

    fn date(self) -> Date {
        let days = self.0 + FROM_A_MARCH_FIRST_TO_THE_EPOCH;
        let era = days.div_euclid(DAYS_IN_FOUR_CENTURIES);
        let day_of_era = days.rem_euclid(DAYS_IN_FOUR_CENTURIES);
        let year_of_era =
            (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;

        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let months_since_march = (5 * day_of_year + 2) / 153;
        let month = (months_since_march + 2) % 12 + 1;

        Date {
            year: year_of_era + era * 400 + i64::from(month <= 2),
            month,
            day: day_of_year - (153 * months_since_march + 2) / 5 + 1,
        }
    }
}

impl Date {
    fn on(year: i64, month: i64, day: i64) -> Day {
        let whole_months = year * 12 + month - 1;
        let (year, month) = (whole_months.div_euclid(12), whole_months.rem_euclid(12) + 1);

        let year = year - i64::from(month <= 2);
        let era = year.div_euclid(400);
        let year_of_era = year.rem_euclid(400);
        let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;

        let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;

        Day(era * DAYS_IN_FOUR_CENTURIES + day_of_era - FROM_A_MARCH_FIRST_TO_THE_EPOCH)
    }

    fn month_name(self) -> &'static str {
        MONTHS[place_in(self.month - 1)]
    }

    fn year_unless_it_is(self, known: i64) -> String {
        if self.year == known {
            String::new()
        } else {
            format!(" {}", self.year)
        }
    }
}

impl Grain {
    pub fn start_of(self, day: Day, week: FirstDay) -> Day {
        let date = day.date();

        match self {
            Self::Day => day,
            Self::Week => day.plus(-day.days_into_a_week_from(week)),
            Self::Month => Date::on(date.year, date.month, 1),
            Self::Year => Date::on(date.year, 1, 1),
        }
    }

    pub fn after(self, start: Day) -> Day {
        let date = start.date();

        match self {
            Self::Day => start.plus(1),
            Self::Week => start.plus(DAYS_A_WEEK),
            Self::Month => Date::on(date.year, date.month + 1, 1),
            Self::Year => Date::on(date.year + 1, 1, 1),
        }
    }

    pub fn short_name(self, start: Day) -> String {
        let date = start.date();

        match self {
            Self::Day | Self::Week => format!("{} {}", date.day, date.month_name()),
            Self::Month if date.month > 1 => date.month_name().to_owned(),
            Self::Month | Self::Year => date.year.to_string(),
        }
    }

    pub fn whole_name(self, start: Day, today: Day) -> String {
        let date = start.date();

        match self {
            Self::Day => start.in_words(today),
            Self::Week => between(start, start.plus(DAYS_A_WEEK - 1), today),
            Self::Month => format!("{} {}", date.month_name(), date.year),
            Self::Year => date.year.to_string(),
        }
    }
}

impl Span {
    pub const ALL: [Self; 4] = [Self::Week, Self::Month, Self::Year, Self::All];

    pub fn label(self) -> &'static str {
        match self {
            Self::Week => "7 days",
            Self::Month => "30 days",
            Self::Year => "12 months",
            Self::All => "All time",
        }
    }

    pub fn reach(self, today: Day) -> Reach {
        Reach::since(self.first_day(today).map_or(Duration::ZERO, |day| {
            let seconds = u64::try_from(day.0 * SECONDS_A_DAY).unwrap_or_default();

            Duration::from_secs(seconds).saturating_sub(SLACK_FOR_ANY_TIME_ZONE)
        }))
    }

    pub(crate) fn first_day(self, today: Day) -> Option<Day> {
        match self {
            Self::Week => Some(today.plus(-6)),
            Self::Month => Some(today.plus(-29)),

            Self::Year => {
                let date = today.date();

                Some(Date::on(date.year, date.month - 11, 1))
            }

            Self::All => None,
        }
    }

    pub(crate) fn has(self, day: Day, today: Day) -> bool {
        self.first_day(today).is_none_or(|first| day >= first)
    }
}

pub(crate) fn between(first: Day, last: Day, today: Day) -> String {
    let (from, to, now) = (first.date(), last.date(), today.date());

    let from_year = from.year_unless_it_is(to.year);
    let to_year = to.year_unless_it_is(now.year);

    let from_month = if (from.year, from.month) == (to.year, to.month) {
        String::new()
    } else {
        format!(" {}", from.month_name())
    };

    if first == last {
        return first.in_words(today);
    }

    format!(
        "{}{from_month}{from_year} – {} {}{to_year}",
        from.day,
        to.day,
        to.month_name()
    )
}

pub(crate) fn day_and_time(
    moment: Duration,
    now: Duration,
    clock: Clock,
    seconds_east: impl Fn(Duration) -> i32,
) -> String {
    let day = Day::of(moment, &seconds_east);
    let today = Day::of(now, &seconds_east);
    let time = time_of_day(moment, clock, seconds_east);

    match today.since(day) {
        0 => format!("Today {time}"),
        1 => format!("Yesterday {time}"),
        _ => format!("{} {time}", day.in_words(today)),
    }
}

pub(crate) fn time_of_day(
    moment: Duration,
    clock: Clock,
    seconds_east: impl Fn(Duration) -> i32,
) -> String {
    clock.time(minutes_since_midnight(moment, seconds_east), None)
}

pub(crate) fn time_with_seconds(
    moment: Duration,
    clock: Clock,
    seconds_east: impl Fn(Duration) -> i32,
) -> String {
    clock.time(
        minutes_since_midnight(moment, seconds_east),
        Some(moment.as_secs() % 60),
    )
}

pub(crate) fn date_and_time(moment: Duration, seconds_east: impl Fn(Duration) -> i32) -> String {
    let Date { year, month, day } = Day::of(moment, &seconds_east).date();
    let minutes = minutes_since_midnight(moment, seconds_east);

    format!(
        "{year}-{month:02}-{day:02} {:02}.{:02}.{:02}",
        minutes / 60,
        minutes % 60,
        moment.as_secs() % 60
    )
}

pub(crate) fn archive_stamp(moment: Duration, seconds_east: impl Fn(Duration) -> i32) -> String {
    let Date { year, month, day } = Day::of(moment, &seconds_east).date();
    let minutes = minutes_since_midnight(moment, seconds_east);

    format!(
        "{year:04}{month:02}{day:02}-{:02}{:02}{:02}",
        minutes / 60,
        minutes % 60,
        moment.as_secs() % 60
    )
}

fn minutes_since_midnight(moment: Duration, seconds_east: impl Fn(Duration) -> i32) -> i64 {
    local_seconds(moment, seconds_east).rem_euclid(SECONDS_A_DAY) / 60
}

fn local_seconds(moment: Duration, seconds_east: impl Fn(Duration) -> i32) -> i64 {
    i64::try_from(moment.as_secs())
        .unwrap_or_default()
        .saturating_add(i64::from(seconds_east(moment)))
}

fn place_in(index: i64) -> usize {
    usize::try_from(index).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SUMMER_BEGINS: Duration = Duration::from_hours(492_985);

    fn on(year: i64, month: i64, day: i64) -> Day {
        Date::on(year, month, day)
    }

    fn in_warsaw(moment: Duration) -> i32 {
        if moment >= SUMMER_BEGINS {
            7_200
        } else {
            3_600
        }
    }

    #[test]
    fn every_day_of_eight_centuries_has_its_date_and_leads_back_to_itself() {
        let mut day = on(1800, 1, 1);
        let mut last = Date {
            year: 1799,
            month: 12,
            day: 31,
        };

        while day < on(2600, 1, 1) {
            let date = day.date();
            let goes_on = date.day == last.day + 1 && date.month == last.month
                || date.day == 1 && (date.month - 1).rem_euclid(12) == last.month % 12;

            assert!(goes_on, "{last:?} is followed by {date:?}");
            assert_eq!(on(date.year, date.month, date.day), day);

            last = date;
            day = day.plus(1);
        }

        assert_eq!(on(1970, 1, 1), Day(0));
        assert_eq!(on(2024, 2, 29).date().day, 29);
        assert_eq!(on(2026, 12, 23).weekday(), "Wed");
    }

    #[test]
    fn a_day_begins_at_midnight_on_the_wall_also_when_the_clocks_change() {
        let a_second = Duration::from_secs(1);
        let last_second_before = SUMMER_BEGINS.saturating_sub(Duration::from_secs(7_201));

        let midnight_before = last_second_before + a_second;
        let last_second = last_second_before + Duration::from_hours(23);
        let midnight_after = last_second + a_second;
        let the_day = on(2026, 3, 29);

        assert_eq!(Day::of(last_second_before, in_warsaw), the_day.plus(-1));
        assert_eq!(Day::of(midnight_before, in_warsaw), the_day);
        assert_eq!(Day::of(last_second, in_warsaw), the_day);
        assert_eq!(Day::of(midnight_after, in_warsaw), the_day.plus(1));
    }

    #[test]
    fn weeks_begin_on_monday_and_months_go_over_the_new_year() {
        let new_year = on(2027, 1, 1);

        assert_eq!(
            Grain::Week.start_of(new_year, FirstDay::Monday),
            on(2026, 12, 28)
        );
        assert_eq!(
            Grain::Week.start_of(new_year, FirstDay::Sunday),
            on(2026, 12, 27)
        );
        assert_eq!(
            Grain::Week.start_of(new_year, FirstDay::Saturday),
            on(2026, 12, 26)
        );
        assert_eq!(Grain::Month.after(on(2026, 12, 1)), new_year);
        assert_eq!(Grain::Year.after(on(2026, 1, 1)), new_year);
        assert_eq!(Span::Year.first_day(on(2026, 12, 23)), Some(on(2026, 1, 1)));
        assert_eq!(Span::Year.first_day(on(2026, 3, 2)), Some(on(2025, 4, 1)));
        assert_eq!(Span::Week.first_day(new_year), Some(on(2026, 12, 26)));
    }

    #[test]
    fn days_and_stretches_name_the_year_only_where_it_is_another() {
        let today = on(2026, 12, 23);

        assert_eq!(on(2026, 12, 1).in_words(today), "Tue 1 Dec");
        assert_eq!(on(2025, 12, 1).in_words(today), "Mon 1 Dec 2025");
        assert_eq!(
            between(on(2026, 12, 14), on(2026, 12, 20), today),
            "14 – 20 Dec"
        );
        assert_eq!(
            between(on(2026, 11, 30), on(2026, 12, 6), today),
            "30 Nov – 6 Dec"
        );
        assert_eq!(
            between(on(2025, 12, 29), on(2026, 1, 4), today),
            "29 Dec 2025 – 4 Jan"
        );
        assert_eq!(between(today, today, today), "Wed 23 Dec");
    }

    #[test]
    fn a_moment_is_told_by_its_day_and_the_clock_on_the_wall() {
        let now = SUMMER_BEGINS + Duration::from_hours(10);
        let told = |hours: u64| {
            day_and_time(
                now.saturating_sub(Duration::from_hours(hours)),
                now,
                Clock::default(),
                in_warsaw,
            )
        };

        assert_eq!(told(0), "Today 13:00");
        assert_eq!(told(11), "Today 01:00");
        assert_eq!(told(12), "Today 00:00");
        assert_eq!(told(13), "Yesterday 23:00");
        assert_eq!(told(48), "Fri 27 Mar 12:00");
    }
}
