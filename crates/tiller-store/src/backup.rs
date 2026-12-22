use std::{
    fs::{self, File, OpenOptions, Permissions},
    io,
    os::unix::fs::{OpenOptionsExt as _, PermissionsExt as _},
    path::{Path, PathBuf},
    time::SystemTime,
};

use jiff::{Timestamp, tz::TimeZone};

use crate::StoreError;

const LONGEST_NAME: usize = 255;
const OWNER_ALONE: u32 = 0o600;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct BackupName(String);

impl BackupName {
    pub fn parse(name: &str) -> Result<Self, StoreError> {
        if name.len() > LONGEST_NAME {
            return Err(StoreError::BackupNameTooLong {
                limit: LONGEST_NAME,
            });
        }

        let is_hidden_or_climbs = name.starts_with('.');
        let is_more_than_a_name = name.contains(['/', '\\']) || name.contains(char::is_control);

        if name.is_empty() || is_hidden_or_climbs || is_more_than_a_name {
            return Err(StoreError::InvalidBackupName(name.to_owned()));
        }

        Ok(Self(name.to_owned()))
    }

    pub fn made_at(moment: SystemTime) -> Self {
        let moment = Timestamp::try_from(moment)
            .unwrap_or_default()
            .to_zoned_datetime(TimeZone::system());

        Self(format!(
            "sqldb-backup-{}.db",
            moment.strftime("%Y%m%d-%H%M%S")
        ))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Restored {
    pub tables: Vec<String>,
    pub namespaces: Vec<String>,
}

#[derive(Debug)]
pub(crate) struct BackupFolder(PathBuf);

impl BackupFolder {
    pub fn new(folder: PathBuf) -> Self {
        Self(folder)
    }

    pub fn path_of(&self, name: &BackupName) -> PathBuf {
        self.0.join(name.as_str())
    }

    pub fn holds(&self, name: &BackupName) -> bool {
        fs::symlink_metadata(self.path_of(name)).is_ok_and(|found| found.is_file())
    }

    pub fn names(&self) -> Result<Vec<BackupName>, StoreError> {
        let entries = match fs::read_dir(&self.0) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            entries => entries.map_err(failed_at(&self.0))?,
        };

        let mut names = Vec::new();

        for entry in entries {
            let entry = entry.map_err(failed_at(&self.0))?;
            let is_file = entry.file_type().is_ok_and(|kind| kind.is_file());

            let name = entry
                .file_name()
                .to_str()
                .and_then(|name| BackupName::parse(name).ok());

            names.extend(name.filter(|_| is_file));
        }

        names.sort();

        Ok(names)
    }

    pub fn delete(&self, name: &BackupName) -> Result<PathBuf, StoreError> {
        let path = self.path_of(name);

        if !self.holds(name) {
            return Err(StoreError::BackupMissing(name.as_str().to_owned()));
        }

        fs::remove_file(&path).map_err(failed_at(&path))?;

        Ok(path)
    }

    pub fn staged(&self) -> Result<Staged, StoreError> {
        fs::create_dir_all(&self.0).map_err(failed_at(&self.0))?;

        Staged::at(self.0.join(".tiller-backup.part"))
    }

    pub fn keep(&self, staged: &Staged, name: &BackupName) -> Result<PathBuf, StoreError> {
        let path = self.path_of(name);

        fs::rename(&staged.0, &path).map_err(failed_at(&path))?;
        File::open(&self.0)
            .and_then(|folder| folder.sync_all())
            .map_err(failed_at(&self.0))?;

        Ok(path)
    }
}

#[derive(Debug)]
pub(crate) struct Staged(PathBuf);

impl Staged {
    pub fn at(path: PathBuf) -> Result<Self, StoreError> {
        if let Err(error) = fs::remove_file(&path)
            && error.kind() != io::ErrorKind::NotFound
        {
            return Err(failed_at(&path)(error));
        }

        created_private(&path)?;

        Ok(Self(path))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn fill_from(&self, original: &Path) -> Result<(), StoreError> {
        let mut source = File::open(original).map_err(failed_at(original))?;
        let mut copy = OpenOptions::new()
            .write(true)
            .open(&self.0)
            .map_err(failed_at(&self.0))?;

        io::copy(&mut source, &mut copy).map_err(failed_at(&self.0))?;

        Ok(())
    }
}

impl Drop for Staged {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

pub(crate) fn made_private(path: &Path) -> Result<(), StoreError> {
    match created_private(path) {
        Err(StoreError::Io { source, .. }) if source.kind() == io::ErrorKind::AlreadyExists => {
            let _ = fs::set_permissions(path, Permissions::from_mode(OWNER_ALONE));

            Ok(())
        }

        created => created,
    }
}

fn created_private(path: &Path) -> Result<(), StoreError> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(OWNER_ALONE)
        .open(path)
        .map(drop)
        .map_err(failed_at(path))
}

pub(crate) fn failed_at(path: &Path) -> impl FnOnce(io::Error) -> StoreError {
    let path = path.to_owned();

    move |source| StoreError::Io { path, source }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use super::*;

    #[test]
    fn a_backup_is_named_by_a_plain_file_name_and_nothing_else() {
        for name in [
            "", ".", "..", "../x", "/etc/x", "a/b", "a\\b", "a\0b", "a\nb", ".hidden",
        ] {
            assert!(
                matches!(BackupName::parse(name), Err(StoreError::InvalidBackupName(named)) if named == name),
                "{name:?}"
            );
        }

        assert!(matches!(
            BackupName::parse(&"a".repeat(LONGEST_NAME + 1)),
            Err(StoreError::BackupNameTooLong { .. })
        ));
        assert_eq!(
            BackupName::parse("vor dem Umbau.db").unwrap().as_str(),
            "vor dem Umbau.db"
        );
    }

    #[test]
    fn a_backup_without_a_name_is_named_after_its_moment() {
        let name = BackupName::made_at(SystemTime::UNIX_EPOCH);
        let digits = "sqldb-backup-19700101-000000.db".len();

        assert_eq!(name.as_str().len(), digits);
        assert!(name.as_str().starts_with("sqldb-backup-19"));
        assert_eq!(BackupName::parse(name.as_str()).unwrap(), name);
    }

    #[test]
    fn only_files_count_as_backups() {
        let place = tempfile::tempdir().unwrap();
        let secret = place.path().join("secret");
        let folder = BackupFolder::new(place.path().join("backups"));
        let link = BackupName::parse("link.db").unwrap();

        assert_eq!(folder.names().unwrap(), []);

        fs::create_dir_all(place.path().join("backups/folder.db")).unwrap();
        fs::write(&secret, "secret").unwrap();
        fs::write(place.path().join("backups/kept.db"), "").unwrap();
        fs::write(place.path().join("backups/.hidden"), "").unwrap();
        symlink(&secret, place.path().join("backups/link.db")).unwrap();

        assert_eq!(
            folder.names().unwrap(),
            [BackupName::parse("kept.db").unwrap()]
        );
        assert!(matches!(
            folder.delete(&link),
            Err(StoreError::BackupMissing(_))
        ));
        assert!(secret.exists());
    }
}
