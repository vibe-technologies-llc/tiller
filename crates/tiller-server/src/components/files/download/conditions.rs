use std::time::{Duration, SystemTime};

use axum::http::{HeaderMap, HeaderName, header};
use tiller_files::Download;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Portion {
    Whole,
    Part { start: u64, end: u64 },
    Beyond,
}

pub fn tag(file: &Download) -> String {
    format!("\"{}\"", file.version())
}

pub fn is_unchanged(asked: &HeaderMap, file: &Download) -> bool {
    if let Some(known) = text(asked, &header::IF_NONE_MATCH) {
        let current = tag(file);

        return known
            .split(',')
            .map(|known| known.trim().trim_start_matches("W/"))
            .any(|known| known == "*" || known == current);
    }

    text(asked, &header::IF_MODIFIED_SINCE)
        .and_then(|since| httpdate::parse_http_date(since).ok())
        .is_some_and(|since| in_whole_seconds(file.modified()) <= since)
}

pub fn portion_of(asked: &HeaderMap, file: &Download) -> Portion {
    let still_the_same = text(asked, &header::IF_RANGE).is_none_or(|known| {
        known == tag(file)
            || httpdate::parse_http_date(known)
                .is_ok_and(|known| known == in_whole_seconds(file.modified()))
    });

    match text(asked, &header::RANGE) {
        Some(range) if still_the_same => portion(range, file.size()),
        _ => Portion::Whole,
    }
}

fn portion(range: &str, size: u64) -> Portion {
    let Some((first, last)) = range
        .trim()
        .strip_prefix("bytes=")
        .filter(|range| !range.contains(','))
        .and_then(|range| range.split_once('-'))
    else {
        return Portion::Whole;
    };

    let (start, end) = match (number(first), number(last)) {
        (Some(start), None) if last.trim().is_empty() => (start, size),
        (Some(start), Some(last)) if start <= last => (start, last.saturating_add(1).min(size)),

        (None, Some(length)) if first.trim().is_empty() => (
            if length == 0 {
                size
            } else {
                size.saturating_sub(length)
            },
            size,
        ),

        _ => return Portion::Whole,
    };

    if start < end {
        Portion::Part { start, end }
    } else {
        Portion::Beyond
    }
}

fn number(text: &str) -> Option<u64> {
    let text = text.trim();

    text.bytes()
        .all(|byte| byte.is_ascii_digit())
        .then(|| text.parse().ok())?
}

fn text<'a>(headers: &'a HeaderMap, name: &HeaderName) -> Option<&'a str> {
    headers.get(name)?.to_str().ok()
}

fn in_whole_seconds(moment: SystemTime) -> SystemTime {
    moment
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(moment, |since| {
            SystemTime::UNIX_EPOCH + Duration::from_secs(since.as_secs())
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_range_is_read_as_the_standard_has_it() {
        let part = |start, end| Portion::Part { start, end };

        for (range, expected) in [
            ("bytes=0-0", part(0, 1)),
            ("bytes=2-4", part(2, 5)),
            ("bytes=8-", part(8, 10)),
            ("bytes=-3", part(7, 10)),
            ("bytes=-30", part(0, 10)),
            ("bytes=5-99999999999999999999", Portion::Whole),
            ("bytes=5-18446744073709551615", part(5, 10)),
            ("bytes=10-", Portion::Beyond),
            ("bytes=-0", Portion::Beyond),
            ("bytes=4-2", Portion::Whole),
            ("bytes=0-1,4-5", Portion::Whole),
            ("bytes=-", Portion::Whole),
            ("bytes=+1-2", Portion::Whole),
            ("lines=1-2", Portion::Whole),
        ] {
            assert_eq!(portion(range, 10), expected, "{range}");
        }

        assert_eq!(portion("bytes=0-", 0), Portion::Beyond);
    }
}
