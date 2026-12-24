use std::{
    fs::{self, OpenOptions},
    io::Write as _,
    os::unix::fs::OpenOptionsExt as _,
    path::{Path, PathBuf},
};

use super::{ImportError, conf::text_of};

const NAME: &str = "tiller";
const ENDING: &str = "toml";
const MOST: usize = 99;
const FOR_ITS_OWNER_ALONE: u32 = 0o600;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Written {
    pub path: PathBuf,
    pub was_there: bool,
}

pub fn write_beside(folder: &Path, text: &str) -> Result<Written, ImportError> {
    for number in 1..=MOST {
        let path = folder.join(if number == 1 {
            format!("{NAME}.{ENDING}")
        } else {
            format!("{NAME}-{number}.{ENDING}")
        });

        match write_to(&path, text) {
            Err(ImportError::FileInTheWay { .. }) => {}
            written => return written,
        }
    }

    Err(ImportError::TooManyFilesInTheWay {
        path: folder.join(format!("{NAME}.{ENDING}")),
        limit: MOST,
    })
}

pub fn write_to(path: &Path, text: &str) -> Result<Written, ImportError> {
    if path.symlink_metadata().is_ok() {
        return if text_of(path).is_ok_and(|there| there == text) {
            Ok(Written {
                path: path.to_owned(),
                was_there: true,
            })
        } else {
            Err(ImportError::FileInTheWay {
                path: path.to_owned(),
            })
        };
    }

    let unwritten = |source| ImportError::FileNotWritten {
        path: path.to_owned(),
        source,
    };

    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(FOR_ITS_OWNER_ALONE)
        .open(path)
        .map_err(unwritten)?;

    if let Err(source) = file
        .write_all(text.as_bytes())
        .and_then(|()| file.sync_all())
    {
        let _ = fs::remove_file(path);

        return Err(unwritten(source));
    }

    Ok(Written {
        path: path.to_owned(),
        was_there: false,
    })
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::{PermissionsExt as _, symlink};

    use super::*;

    #[test]
    fn a_file_is_written_beside_what_is_there_and_not_twice() {
        let folder = tempfile::tempdir().unwrap();
        let own = folder.path().join("tiller.toml");
        let beside = folder.path().join("tiller-2.toml");

        fs::write(&own, "mine").unwrap();

        let first = write_beside(folder.path(), "imported").unwrap();
        let second = write_beside(folder.path(), "imported").unwrap();
        let mode = fs::metadata(&beside).unwrap().permissions().mode();

        assert_eq!((&first.path, first.was_there), (&beside, false));
        assert_eq!((&second.path, second.was_there), (&beside, true));
        assert_eq!(fs::read_to_string(&own).unwrap(), "mine");
        assert_eq!(mode & 0o777, FOR_ITS_OWNER_ALONE);
    }

    #[test]
    fn a_named_file_is_never_written_over_not_even_through_a_link() {
        let folder = tempfile::tempdir().unwrap();
        let link = folder.path().join("link.toml");

        symlink(folder.path().join("elsewhere"), &link).unwrap();

        assert!(matches!(
            write_to(&link, "imported"),
            Err(ImportError::FileInTheWay { .. })
        ));
        assert!(!folder.path().join("elsewhere").exists());
    }
}
