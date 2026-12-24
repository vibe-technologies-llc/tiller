use std::{cmp::Reverse, sync::Arc, time::Duration};

use super::FilmProbe;
use crate::{
    Action, FileItem, FilePath, Files, Phase, Session, TimelapseBlank, TimelapseDeed,
    calendar::day_and_time, format,
};

const FOLDER: &str = "timelapse";
const FILM_ENDING: &str = ".mp4";
const PACKED_ENDING: &str = "_frames.zip";
const PICTURE_ENDING: &str = ".jpg";
const FILM_BEGINNING: &str = "timelapse_";
const DIGITS_OF_A_DATE: usize = 8;
const DIGITS_OF_A_TIME: usize = 4;
const HALF_A_SECOND: Duration = Duration::from_millis(500);
const BETWEEN_FACTS: &str = " · ";

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum FilmKind {
    Video,
    Pictures,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Film {
    pub path: FilePath,
    pub kind: FilmKind,
    pub name: String,
    pub picture: Option<String>,
    pub when: String,
    pub size: String,
    pub length: Option<String>,
    pub in_short: String,
    pub in_words: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Films {
    pub films: Vec<Film>,
    pub more: usize,
    pub blank: Option<TimelapseBlank>,
}

impl Films {
    pub const AT_ONCE: usize = 12;

    pub fn folder() -> FilePath {
        FilePath::in_root(FOLDER, "").unwrap_or_default()
    }

    pub fn of(
        session: &Session,
        most: usize,
        now: Duration,
        seconds_east: impl Fn(Duration) -> i32,
    ) -> Self {
        let found = newest_first(session.files());

        Self {
            films: found
                .iter()
                .take(most)
                .map(|item| Film::of(session, item, now, &seconds_east))
                .collect(),
            more: found.len().saturating_sub(most),
            blank: found.is_empty().then(|| without_films(session)),
        }
    }

    pub fn next_to_measure(session: &Session, most: usize) -> Option<FilmProbe> {
        let timelapse = session.timelapse();

        newest_first(session.files())
            .into_iter()
            .take(most)
            .filter(|item| kind_of(item) == Some(FilmKind::Video))
            .find(|item| !timelapse.is_measured(&item.path, item.modified))
            .map(|item| {
                FilmProbe::of(
                    item.path.clone(),
                    item.modified,
                    item.size.unwrap_or_default(),
                )
            })
    }
}

impl Film {
    pub fn delete(&self) -> Action {
        TimelapseDeed::Delete {
            film: self.path.clone(),
        }
        .into()
    }

    pub fn is_a_video(&self) -> bool {
        self.kind == FilmKind::Video
    }

    pub(super) fn picture_beside(files: &Files, film: &FilePath) -> Option<FilePath> {
        let stem = film.name().strip_suffix(FILM_ENDING)?;
        let picture = film.parent()?.join(&format!("{stem}{PICTURE_ENDING}"))?;

        files.item(&picture).map(|item| item.path.clone())
    }

    fn of(
        session: &Session,
        item: &Arc<FileItem>,
        now: Duration,
        seconds_east: impl Fn(Duration) -> i32,
    ) -> Self {
        let kind = kind_of(item).unwrap_or(FilmKind::Video);
        let name = title(item.name());

        let picture = Self::picture_beside(session.files(), &item.path).map(|picture| {
            let modified = item.modified.unwrap_or_default().as_secs();

            format!("{}?modified={modified}", picture.served_at())
        });

        let when = item
            .modified
            .map(|moment| day_and_time(moment, now, session.units().clock, seconds_east));
        let length = session
            .timelapse()
            .length_of(&item.path, item.modified)
            .map(playing_time);
        let size = item.size.map(format::size);

        let what = match kind {
            FilmKind::Video => "Video",
            FilmKind::Pictures => "Single pictures",
        };
        let told: Vec<_> = [
            (kind == FilmKind::Pictures).then(|| what.to_owned()),
            when.clone(),
            length.clone(),
            size.clone(),
        ]
        .into_iter()
        .flatten()
        .collect();

        Self {
            in_words: format!("{what} of {name}. {}", told.join(", ")),
            in_short: told.join(BETWEEN_FACTS),
            path: item.path.clone(),
            when: when.unwrap_or_default(),
            size: size.unwrap_or_default(),
            kind,
            name,
            picture,
            length,
        }
    }
}

pub(super) fn playing_time(length: Duration) -> String {
    let nearest_second = length.saturating_add(HALF_A_SECOND).as_secs();

    format::duration(Duration::from_secs(nearest_second.max(1)))
}

fn newest_first(files: &Files) -> Vec<&Arc<FileItem>> {
    let mut found: Vec<_> = files
        .items_in(&Films::folder())
        .filter(|item| kind_of(item).is_some())
        .collect();

    found.sort_by(|one, other| {
        (Reverse(one.modified), one.name()).cmp(&(Reverse(other.modified), other.name()))
    });
    found
}

fn kind_of(item: &FileItem) -> Option<FilmKind> {
    let name = item.name();

    if item.is_folder() {
        None
    } else if name.ends_with(FILM_ENDING) {
        Some(FilmKind::Video)
    } else if name.ends_with(PACKED_ENDING) {
        Some(FilmKind::Pictures)
    } else {
        None
    }
}

fn title(file: &str) -> String {
    let stem = file
        .strip_suffix(FILM_ENDING)
        .or_else(|| file.strip_suffix(PACKED_ENDING))
        .unwrap_or(file);
    let printed = stem.strip_prefix(FILM_BEGINNING).unwrap_or(stem);

    match without_its_moment(printed) {
        Some(name) if !name.is_empty() => name.to_owned(),
        _ => printed.to_owned(),
    }
}

fn without_its_moment(printed: &str) -> Option<&str> {
    let are_digits =
        |text: &str, count| text.len() == count && text.bytes().all(|byte| byte.is_ascii_digit());

    let (rest, time) = printed.rsplit_once('_')?;
    let (name, date) = rest.rsplit_once('_')?;
    let time = time.split_once('-').map_or(time, |(time, _)| time);

    (are_digits(date, DIGITS_OF_A_DATE) && are_digits(time, DIGITS_OF_A_TIME)).then_some(name)
}

fn without_films(session: &Session) -> TimelapseBlank {
    let files = session.files();
    let folder = Films::folder();

    let saying = |title, words: &str| TimelapseBlank {
        title,
        words: words.to_owned(),
        can_try_again: false,
    };

    if let Some(problem) = files.problem_in(&folder).or(files.problem()) {
        return TimelapseBlank {
            can_try_again: true,
            ..saying("The videos could not be read", problem)
        };
    }

    if files.is_known(&folder) {
        return saying(
            "No videos yet",
            "The first one appears here a little after a recorded print.",
        );
    }

    match session.phase() {
        Phase::Offline | Phase::Refused => saying(
            "No videos to show",
            "They appear here once the printer answers.",
        ),

        Phase::Opening | Phase::Waiting | Phase::Live => saying("Reading the videos", ""),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn how_long_a_film_plays_is_told_to_the_nearest_second_as_players_tell_it() {
        let told = [40, 500, 1499, 1500, 6666]
            .map(Duration::from_millis)
            .map(playing_time);

        assert_eq!(told, ["1 s", "1 s", "1 s", "2 s", "7 s"]);
    }

    #[test]
    fn a_film_is_named_after_its_print() {
        for (file, name) in [
            ("timelapse_benchy.gcode_20261224_1031.mp4", "benchy.gcode"),
            ("timelapse_big_ben_20261224_1031-2.mp4", "big_ben"),
            ("timelapse_big_ben_20261224_1031_frames.zip", "big_ben"),
            ("timelapse_benchy_monday.mp4", "benchy_monday"),
            ("timelapse__20261224_1031.mp4", "_20261224_1031"),
            ("holiday.mp4", "holiday"),
        ] {
            assert_eq!(title(file), name, "{file}");
        }
    }
}
