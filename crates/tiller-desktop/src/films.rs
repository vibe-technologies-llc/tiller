use std::{
    cmp::Reverse,
    fs, io,
    path::{Path, PathBuf},
    time::SystemTime,
};

use gpui::App;

use crate::folders::films_folder;

const KEPT: usize = 5;
const HARMLESS: &str = "._- ";

#[derive(Clone, Debug)]
pub struct FilmStore {
    folder: PathBuf,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Shelved {
    Here(PathBuf),
    NotYet(PathBuf),
}

#[cfg(test)]
pub struct Played(pub PathBuf);

#[cfg(test)]
impl gpui::Global for Played {}

#[cfg(not(test))]
pub fn open_with_the_player(film: &Path, cx: &mut App) {
    cx.open_with_system(film);
}

#[cfg(test)]
pub fn open_with_the_player(film: &Path, cx: &mut App) {
    cx.set_global(Played(film.to_owned()));
}

impl FilmStore {
    pub fn at(folder: PathBuf) -> Self {
        Self { folder }
    }

    pub fn usual() -> Option<Self> {
        films_folder().filter(|_| !cfg!(test)).map(Self::at)
    }

    pub fn look_for(&self, name: &str, size: u64) -> io::Result<Shelved> {
        let place = self.folder.join(harmless(name));
        let is_whole = fs::metadata(&place).is_ok_and(|about| about.len() == size);

        if is_whole {
            return Ok(Shelved::Here(place));
        }

        fs::create_dir_all(&self.folder)?;
        self.make_room()?;

        Ok(Shelved::NotYet(place))
    }

    fn make_room(&self) -> io::Result<()> {
        let mut kept: Vec<(Reverse<SystemTime>, PathBuf)> = fs::read_dir(&self.folder)?
            .filter_map(Result::ok)
            .filter_map(|film| {
                let modified = film.metadata().ok()?.modified().ok()?;

                Some((Reverse(modified), film.path()))
            })
            .collect();

        kept.sort();

        for (_, film) in kept.iter().skip(KEPT - 1) {
            let _a_player_may_still_hold_it = fs::remove_file(film);
        }

        Ok(())
    }
}

fn harmless(name: &str) -> String {
    name.chars()
        .map(|letter| {
            if letter.is_alphanumeric() || HARMLESS.contains(letter) {
                letter
            } else {
                '_'
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn a_film_fetched_before_is_not_fetched_again_unless_it_was_cut_short() {
        let folder = tempfile::tempdir().unwrap();
        let films = FilmStore::at(folder.path().join("films"));

        let Ok(Shelved::NotYet(place)) = films.look_for("a.mp4", 4) else {
            panic!("there is none yet");
        };

        fs::write(&place, "film").unwrap();

        assert_eq!(
            films.look_for("a.mp4", 4).unwrap(),
            Shelved::Here(place.clone())
        );
        assert_eq!(films.look_for("a.mp4", 9).unwrap(), Shelved::NotYet(place));
    }

    #[test]
    fn only_the_films_fetched_last_are_kept() {
        let folder = tempfile::tempdir().unwrap();
        let films = FilmStore::at(folder.path().to_owned());

        for age in 0..8 {
            let film = fs::File::create(folder.path().join(format!("{age}.mp4"))).unwrap();

            film.set_modified(SystemTime::now() - Duration::from_hours(age))
                .unwrap();
        }

        films.look_for("new.mp4", 1).unwrap();

        let mut left: Vec<_> = fs::read_dir(folder.path())
            .unwrap()
            .map(|film| film.unwrap().file_name())
            .collect();

        left.sort();

        assert_eq!(left, ["0.mp4", "1.mp4", "2.mp4", "3.mp4"]);
    }

    #[test]
    fn a_name_from_the_server_stays_in_the_folder() {
        assert_eq!(harmless("../a:b\\c.mp4"), ".._a_b_c.mp4");
        assert_eq!(harmless("Würfel 2.mp4"), "Würfel 2.mp4");
    }
}
