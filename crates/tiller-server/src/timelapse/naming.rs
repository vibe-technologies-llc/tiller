use std::time::SystemTime;

use jiff::{Timestamp, ZonedDateTime, fmt::strtime, tz::TimeZone};
use tiller_files::{Address, Files, FilesError, RelativePath};
use tiller_protocol::calls::timelapse::TimelapseSettings;

use super::ROOT;

const LONGEST_NAME: usize = 180;
const MOST_TRIES: u32 = 1000;

pub fn local(moment: SystemTime) -> ZonedDateTime {
    Timestamp::try_from(moment)
        .unwrap_or_default()
        .to_zoned_datetime(TimeZone::system())
}

pub fn name_of(print: &str, settings: &TimelapseSettings, moment: &ZonedDateTime) -> String {
    let usual = TimelapseSettings::default().time_format_code;

    let written = strtime::format(&settings.time_format_code, moment)
        .or_else(|_| strtime::format(&usual, moment))
        .unwrap_or_default();

    fit_for_a_file(&format!("timelapse_{print}_{written}"))
}

pub fn free_name(files: &Files, wanted: &str, endings: &[&str]) -> Result<String, FilesError> {
    let is_free = |name: &str| -> Result<bool, FilesError> {
        for ending in endings {
            let path = RelativePath::parse(&format!("{name}{ending}"))?;

            if files.open_file(&Address::new(ROOT, path)).is_ok() {
                return Ok(false);
            }
        }

        Ok(true)
    };

    for number in 1..MOST_TRIES {
        let name = if number == 1 {
            wanted.to_owned()
        } else {
            format!("{wanted}-{number}")
        };

        if is_free(&name)? {
            return Ok(name);
        }
    }

    Ok(wanted.to_owned())
}

fn fit_for_a_file(name: &str) -> String {
    let mut fit = String::new();

    for character in name.chars() {
        let character = if character.is_control() || "/\\:*?\"<>|".contains(character) {
            '-'
        } else {
            character
        };

        if fit.len() + character.len_utf8() > LONGEST_NAME {
            break;
        }

        fit.push(character);
    }

    fit
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    fn named(print: &str, format: &str) -> String {
        let settings = TimelapseSettings {
            time_format_code: format.to_owned(),
            ..TimelapseSettings::default()
        };
        let moment = date(2026, 12, 24)
            .at(18, 5, 0, 0)
            .to_zoned_datetime(TimeZone::UTC)
            .unwrap();

        name_of(print, &settings, &moment)
    }

    #[test]
    fn a_video_is_named_after_its_print_and_the_time() {
        assert_eq!(
            named("benchy.gcode", "%Y%m%d_%H%M"),
            "timelapse_benchy.gcode_20261224_1805"
        );
        assert_eq!(
            named("benchy.gcode", "%d/%m %H:%M"),
            "timelapse_benchy.gcode_24-12 18-05"
        );
    }

    #[test]
    fn a_way_to_write_the_time_that_makes_no_sense_costs_no_video() {
        assert_eq!(named("a.gcode", "%Y%"), "timelapse_a.gcode_20261224_1805");
        assert!(named(&"ł".repeat(300), "%Y").len() <= LONGEST_NAME);
    }
}
