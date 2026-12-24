use std::io::{self, Write as _};

use crate::{
    Address, Files, FilesError, change::make_folder, files::Found, handle::kind,
    scratch::is_scratch,
};

impl Files {
    pub fn keep(&self, address: &Address, contents: &[u8]) -> Result<(), FilesError> {
        let failed = || FilesError::at(address.to_string());

        let (folder, name) = address
            .split()
            .ok_or_else(|| FilesError::RootItself(address.root.clone()))?;
        let into = self.folder_made_at(&folder)?;

        self.room_for(contents.len() as u64, &into.handle)?;

        let (scratch, mut file) = self.scratch_file(&into.handle).map_err(failed())?;

        file.write_all(contents).map_err(failed())?;
        scratch.take_the_name(name.as_ref()).map_err(failed())
    }

    pub fn sweep_folder(
        &self,
        folder: &Address,
        is_swept: impl Fn(&str) -> bool,
    ) -> Result<usize, FilesError> {
        let Some(found) = self.find(folder)?.filter(|found| found.handle.is_folder()) else {
            return Ok(0);
        };
        let names = found
            .handle
            .names()
            .map_err(FilesError::at(folder.to_string()))?;

        let mut swept = 0;

        for name in names {
            let Some(name) = name
                .to_str()
                .filter(|name| is_scratch(name.as_ref()) || is_swept(name))
            else {
                continue;
            };

            swept += usize::from(self.discard_from(&found, name).is_ok());
        }

        Ok(swept)
    }

    fn folder_made_at(&self, address: &Address) -> Result<Found, FilesError> {
        if let Some(found) = self.find(address)? {
            return Some(found)
                .filter(|found| found.handle.is_folder())
                .ok_or_else(|| FilesError::FolderMissing(address.to_string()));
        }

        match make_folder(&self.spot(address)?) {
            Err(error) if error.kind() != io::ErrorKind::AlreadyExists => {
                Err(FilesError::at(address.to_string())(error))
            }

            _ => self.folder(address),
        }
    }

    fn discard_from(&self, folder: &Found, name: &str) -> io::Result<()> {
        let Some(stat) = folder.handle.stat_of(name.as_ref())? else {
            return Ok(());
        };

        self.scratch_out_of(&folder.handle, name.as_ref(), kind(&stat))?
            .remove()
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, sync::Arc};

    use tempfile::TempDir;

    use super::*;
    use crate::{Access, InUse, Root, Usage};

    #[derive(Debug)]
    struct NothingInUse;

    impl Usage for NothingInUse {
        fn in_use(&self) -> InUse {
            InUse::Nothing
        }
    }

    fn files() -> (TempDir, Files) {
        let folder = tempfile::tempdir().unwrap();
        let root =
            Root::new("frames", folder.path().join("frames"), Access::ReadOnly).made_if_missing();

        let files = Files::open([root], [], Arc::new(NothingInUse));

        (folder, files)
    }

    fn address(text: &str) -> Address {
        Address::parse(text).unwrap()
    }

    #[test]
    fn what_we_keep_ourselves_is_only_read_by_everybody_else() {
        let (folder, files) = files();
        let frame = address("frames/1/a.jpg");

        files.keep(&frame, b"one").unwrap();
        files.keep(&frame, b"two").unwrap();

        assert_eq!(
            fs::read(folder.path().join("frames/1/a.jpg")).unwrap(),
            b"two"
        );
        assert!(matches!(
            files.delete_file(&frame),
            Err(FilesError::NotDeletable(_))
        ));
        assert_eq!(files.open_file(&frame).unwrap().size(), 3);
    }

    #[test]
    fn a_full_disk_keeps_nothing_and_leaves_nothing_behind() {
        let (folder, files) = files();

        files.leave_free(u64::MAX);

        assert!(matches!(
            files.keep(&address("frames/1/a.jpg"), b"one"),
            Err(FilesError::NoRoom)
        ));
        assert_eq!(
            fs::read_dir(folder.path().join("frames/1"))
                .unwrap()
                .count(),
            0
        );
    }

    #[test]
    fn sweeping_takes_what_is_named_and_what_was_never_finished() {
        let (folder, files) = files();
        let at = |name: &str| folder.path().join("frames").join(name);

        for name in ["1", "2", "of-its-owner"] {
            files
                .keep(&address(&format!("frames/{name}/a.jpg")), b"one")
                .unwrap();
        }

        fs::write(at(".tiller-0-1.part"), "half").unwrap();

        let swept = files
            .sweep_folder(&address("frames"), |name| name == "1")
            .unwrap();

        assert_eq!(swept, 2);
        assert!(!at("1").exists());
        assert!(at("2/a.jpg").exists());
        assert!(at("of-its-owner").exists());
        assert_eq!(
            files
                .sweep_folder(&address("frames/never"), |_| true)
                .unwrap(),
            0
        );
    }
}
