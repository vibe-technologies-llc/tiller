use std::io;

use rustix::fs::{AtFlags, FileType, mkdirat};

use crate::{
    Address, Files, FilesError, ItemInfo, handle::kind, ours::Step, scratch::FOR_EVERYONE,
    spot::Spot,
};

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Action {
    CreateFile,
    CreateFolder,
    DeleteFile,
    DeleteFolder,
    MoveFile,
    MoveFolder,
    ModifyFile,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub action: Action,
    pub address: Address,
    pub info: ItemInfo,
    pub source: Option<Address>,
}

impl Change {
    fn removing(action: Action, address: &Address) -> Self {
        Self {
            action,
            address: address.clone(),
            info: ItemInfo::default(),
            source: None,
        }
    }
}

impl Files {
    pub fn create_folder(&self, address: &Address) -> Result<Change, FilesError> {
        let spot = self
            .spot(address)?
            .writable(|_| FilesError::FolderReadOnly)?
            .fit_for_something_new()?;

        self.as_ours(Step::Placed(spot.real()), || make_folder(&spot))
            .map_err(|error| match error.kind() {
                io::ErrorKind::AlreadyExists => FilesError::AlreadyExists(address.to_string()),
                _ => FilesError::at(address.to_string())(error),
            })?;

        Ok(self.changed(Action::CreateFolder, &spot, None))
    }

    pub fn delete_file(&self, address: &Address) -> Result<Change, FilesError> {
        let spot = self
            .spot(address)?
            .writable(|address| FilesError::NotDeletable(address.to_string()))?;

        if spot
            .stat()?
            .is_none_or(|stat| spot.leads_to_a_folder(&stat))
        {
            return Err(FilesError::NotAFile(address.to_string()));
        }

        let _unheld = self.unheld(&[&spot])?;

        self.as_ours(Step::Removed(spot.real()), || spot.unlink(AtFlags::empty()))
            .map_err(FilesError::at(address.to_string()))?;

        Ok(Change::removing(Action::DeleteFile, address))
    }

    pub fn delete_folder(
        &self,
        address: &Address,
        with_contents: bool,
    ) -> Result<Change, FilesError> {
        let spot = self
            .spot(address)?
            .writable(|_| FilesError::FolderReadOnly)?;

        if spot
            .stat()?
            .is_none_or(|stat| kind(&stat) != FileType::Directory)
        {
            return Err(FilesError::FolderMissing(address.to_string()));
        }

        self.has_reserved_below(&spot.real())?;

        if with_contents {
            self.remove(&spot, FileType::Directory)?;
        } else {
            let _unheld = self.unheld(&[&spot])?;

            self.as_ours(Step::Removed(spot.real()), || {
                spot.unlink(AtFlags::REMOVEDIR)
            })
            .map_err(|error| match error.kind() {
                io::ErrorKind::DirectoryNotEmpty => FilesError::NotEmpty(address.to_string()),
                _ => FilesError::at(address.to_string())(error),
            })?;
        }

        Ok(Change::removing(Action::DeleteFolder, address))
    }

    pub(crate) fn remove(&self, spot: &Spot, kind: FileType) -> Result<(), FilesError> {
        let failed = || FilesError::at(spot.address.to_string());

        let doomed = {
            let _unheld = self.unheld(&[spot])?;

            self.as_ours(Step::Removed(spot.real()), || self.set_aside(spot, kind))
                .map_err(failed())?
        };

        let leftover = doomed.name().to_owned();

        doomed.remove().map_err(|error| {
            if let Ok(_unheld) = self.unheld(&[spot]) {
                let _ = spot.take_over(&spot.folder, &leftover);
            }

            failed()(error)
        })
    }

    pub(crate) fn changed(&self, action: Action, spot: &Spot, source: Option<Address>) -> Change {
        let info = spot
            .name
            .to_str()
            .and_then(|name| self.look_at(&spot.folder, spot.access, name).ok().flatten())
            .map_or_default(|seen| seen.info);

        Change {
            action,
            address: spot.address.clone(),
            info,
            source,
        }
    }
}

pub(crate) fn make_folder(spot: &Spot) -> io::Result<()> {
    mkdirat(&spot.folder, &spot.name, FOR_EVERYONE)?;

    let _ = spot.folder.sync();

    Ok(())
}
