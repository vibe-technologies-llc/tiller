use std::{
    fs,
    io::{self, Write as _},
    path::{Path, PathBuf},
    sync::Arc,
};

use parking_lot::Mutex;

use crate::{error::DesktopError, preferences::Preferences};

const UNFINISHED: &str = "toml.new";

pub struct Memory {
    pub preferences: Preferences,
    file: Option<Arc<SettingsFile>>,
    edition: u64,
}

pub struct Draft {
    file: Arc<SettingsFile>,
    preferences: Preferences,
    edition: u64,
}

struct SettingsFile {
    path: PathBuf,
    newest: Mutex<u64>,
}

impl Memory {
    pub fn open(path: Result<PathBuf, DesktopError>) -> (Self, Option<DesktopError>) {
        let read = path.and_then(|path| Ok((read_if_there(&path)?, path)));

        match read {
            Ok((preferences, path)) => {
                let file = SettingsFile {
                    path,
                    newest: Mutex::new(0),
                };

                (Self::holding(preferences, Some(Arc::new(file))), None)
            }

            Err(problem) => (Self::holding(Preferences::default(), None), Some(problem)),
        }
    }

    #[cfg(test)]
    pub fn folder(&self) -> Option<&Path> {
        self.file.as_deref().and_then(|file| file.path.parent())
    }

    pub fn draft(&mut self) -> Option<Draft> {
        self.edition += 1;

        self.file.as_ref().map(|file| Draft {
            file: Arc::clone(file),
            preferences: self.preferences.clone(),
            edition: self.edition,
        })
    }

    fn holding(preferences: Preferences, file: Option<Arc<SettingsFile>>) -> Self {
        Self {
            preferences,
            file,
            edition: 0,
        }
    }
}

impl Draft {
    pub fn save(&self) -> Result<(), DesktopError> {
        let mut newest = self.file.newest.lock();

        if self.edition <= *newest {
            return Ok(());
        }

        let text = self.preferences.write()?;

        replace(&self.file.path, &text).map_err(|source| DesktopError::SettingsNotWritten {
            path: self.file.path.clone(),
            source,
        })?;
        *newest = self.edition;

        Ok(())
    }
}

fn read_if_there(path: &Path) -> Result<Preferences, DesktopError> {
    match fs::read_to_string(path) {
        Ok(text) => Preferences::read(&text, path),
        Err(problem) if problem.kind() == io::ErrorKind::NotFound => Ok(Preferences::default()),

        Err(source) => Err(DesktopError::SettingsUnreadable {
            path: path.to_owned(),
            source,
        }),
    }
}

fn replace(path: &Path, text: &str) -> io::Result<()> {
    let unfinished = path.with_extension(UNFINISHED);

    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }

    let mut file = fs::File::create(&unfinished)?;

    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    drop(file);

    fs::rename(&unfinished, path)
}

#[cfg(test)]
mod tests {
    use tiller_client::Page;

    use super::*;

    fn settings_in(folder: &tempfile::TempDir) -> PathBuf {
        folder.path().join("tiller").join("desktop.toml")
    }

    #[test]
    fn what_is_saved_is_there_the_next_time() {
        let folder = tempfile::tempdir().unwrap();
        let path = settings_in(&folder);

        let (mut memory, problem) = Memory::open(Ok(path.clone()));

        assert!(problem.is_none());

        memory.preferences.page = Page::Console;
        memory.draft().unwrap().save().unwrap();

        let (again, _) = Memory::open(Ok(path));

        assert_eq!(again.preferences, memory.preferences);
    }

    #[test]
    fn a_slow_save_does_not_undo_a_later_one() {
        let folder = tempfile::tempdir().unwrap();
        let path = settings_in(&folder);
        let (mut memory, _) = Memory::open(Ok(path.clone()));

        memory.preferences.page = Page::Files;

        let slow = memory.draft().unwrap();

        memory.preferences.page = Page::Queue;

        let quick = memory.draft().unwrap();

        quick.save().unwrap();
        slow.save().unwrap();

        assert_eq!(Memory::open(Ok(path)).0.preferences.page, Page::Queue);
    }

    #[test]
    fn a_file_that_cannot_be_read_is_left_as_it_is() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("desktop.toml");

        for text in ["version = 99\n", "not settings at all"] {
            fs::write(&path, text).unwrap();

            let (mut memory, problem) = Memory::open(Ok(path.clone()));

            assert!(problem.is_some());
            assert!(memory.draft().is_none());
            assert_eq!(fs::read_to_string(&path).unwrap(), text);
        }
    }
}
