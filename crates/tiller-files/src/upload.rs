use std::{
    fmt::{self, Debug, Formatter, Write as _},
    fs::File,
    io::Write as _,
    os::fd::{AsFd, BorrowedFd},
    sync::Arc,
};

use rustix::fs::{AtFlags, FileType};
use sha2::{Digest as _, Sha256};

use crate::{
    Access, Action, Address, Change, Files, FilesError, RelativePath,
    change::make_folder,
    draft::Draft,
    handle::{Handle, kind},
    listing::{GCODE_ROOT, is_packaged_gcode},
    ours::Step,
    scratch::Scratch,
    spot::Spot,
};

pub struct Upload {
    files: Arc<Files>,
    scratch: Scratch,
    file: File,
    digest: Sha256,
    size: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Destination {
    pub root: String,
    pub folder: RelativePath,
    pub name: RelativePath,
    pub checksum: Option<String>,
}

impl Destination {
    pub fn is_a_package(&self) -> bool {
        self.root == GCODE_ROOT && is_packaged_gcode(&self.name)
    }

    pub(crate) fn name_on_arrival(&self) -> RelativePath {
        if self.is_a_package() {
            self.name.with_extension("gcode")
        } else {
            self.name.clone()
        }
    }
}

#[derive(Debug)]
pub struct Received {
    pub folders: Vec<Change>,
    pub file: Change,
    pub not_labelled: Option<FilesError>,
}

impl Files {
    pub fn is_rewritten_on_arrival(&self, destination: &Destination) -> bool {
        destination.is_a_package() || self.labels_objects_of(destination)
    }

    pub fn refuse_upload_over_what_is_in_use(
        &self,
        destination: &Destination,
    ) -> Result<(), FilesError> {
        let Destination { root, folder, .. } = destination;
        let arriving = folder.join(&destination.name_on_arrival());

        self.refuse_if_in_use(&Address::new(root, arriving))
            .map_err(as_an_upload)
    }

    pub fn receive(
        self: &Arc<Self>,
        root: &str,
        folder: &RelativePath,
    ) -> Result<Upload, FilesError> {
        let expected = Address::new(root, folder.clone());

        if self.root(root)?.access() == Access::ReadOnly {
            return Err(FilesError::DestinationReadOnly(root.to_owned()));
        }

        let beside = match self.find(&expected)? {
            Some(found) if found.handle.is_folder() && found.access == Access::ReadWrite => found,
            _ => self.folder(&Address::new(root, RelativePath::default()))?,
        };

        let (scratch, file) = self
            .scratch_file(&beside.handle)
            .map_err(FilesError::at(expected.to_string()))?;

        Ok(Upload {
            files: self.clone(),
            scratch,
            file,
            digest: Sha256::new(),
            size: 0,
        })
    }

    fn make_way(&self, top: Address, folder: &RelativePath) -> Result<Vec<Spot>, FilesError> {
        let mut made = Vec::new();
        let mut reached = top;

        for name in folder.components() {
            reached = reached.child(name);

            if self.find(&reached)?.is_some() {
                continue;
            }

            let made_one = self
                .spot(&reached)
                .and_then(|spot| {
                    spot.writable(|address| FilesError::DestinationReadOnly(address.root.clone()))
                })
                .and_then(Spot::fit_for_something_new)
                .and_then(|spot| {
                    match self.as_ours(Step::Placed(spot.real()), || make_folder(&spot)) {
                        Ok(()) => Ok(Some(spot)),
                        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Ok(None),
                        Err(error) => Err(FilesError::at(reached.to_string())(error)),
                    }
                });

            match made_one {
                Ok(spot) => made.extend(spot),

                Err(error) => {
                    self.unmake(&made);

                    return Err(error);
                }
            }
        }

        Ok(made)
    }

    fn unmake(&self, folders: &[Spot]) {
        for folder in folders.iter().rev() {
            let _ = self.as_ours(Step::Removed(folder.real()), || {
                folder.unlink(AtFlags::REMOVEDIR)
            });
        }
    }
}

impl Upload {
    pub fn refuse_without_room(&self) -> Result<(), FilesError> {
        self.files.room_for(0, self.scratch.folder())
    }

    pub fn write(&mut self, bytes: &[u8]) -> Result<(), FilesError> {
        let failed = || FilesError::at("the upload");

        self.files
            .room_for(bytes.len() as u64, self.scratch.folder())?;
        self.file.write_all(bytes).map_err(failed())?;
        self.digest.update(bytes);
        self.size += bytes.len() as u64;

        Ok(())
    }

    pub fn finish(mut self, destination: &Destination) -> Result<Received, FilesError> {
        let Destination {
            root,
            folder,
            name,
            checksum,
        } = destination;

        self.verify(checksum.as_deref())?;

        let top = Address::new(root, RelativePath::default());
        let address = Address::new(root, folder.join(&destination.name_on_arrival()));

        if name.is_empty() {
            return Err(FilesError::UnfitName(String::new()));
        }

        if self.files.root(root)?.access() == Access::ReadOnly {
            return Err(FilesError::DestinationReadOnly(root.clone()));
        }

        let files = self.files.clone();

        if destination.is_a_package() {
            let package = Address::new(root, folder.join(name)).to_string();
            let unpacked = files.unpack(&self.file, self.scratch.folder(), &package)?;

            self.become_the(unpacked);
        }

        let not_labelled = if files.labels_objects_of(destination) {
            self.label_objects(&address.to_string()).err()
        } else {
            None
        };

        let made = files.make_way(top, folder)?;

        match self.settle(&address) {
            Ok(file) => Ok(Received {
                folders: made
                    .iter()
                    .map(|spot| files.changed(Action::CreateFolder, spot, None))
                    .collect(),
                file,
                not_labelled,
            }),

            Err(error) => {
                files.unmake(&made);

                Err(error)
            }
        }
    }

    fn label_objects(&mut self, name: &str) -> Result<(), FilesError> {
        let labelled = self
            .files
            .label_objects(&self.file, self.scratch.folder(), name)?;

        if let Some(labelled) = labelled {
            self.become_the(labelled);
        }

        Ok(())
    }

    fn become_the(&mut self, draft: Draft) {
        let Draft {
            scratch,
            file,
            size,
        } = draft;

        self.scratch = scratch;
        self.file = file;
        self.size = size;
    }

    fn verify(&self, checksum: Option<&str>) -> Result<(), FilesError> {
        let Some(expected) = checksum.map(str::to_lowercase) else {
            return Ok(());
        };

        let calculated = in_hex(&self.digest.clone().finalize());

        if expected == calculated {
            Ok(())
        } else {
            Err(FilesError::ChecksumMismatch {
                expected,
                calculated,
            })
        }
    }

    fn settle(self, address: &Address) -> Result<Change, FilesError> {
        let failed = || FilesError::at(address.to_string());

        let files = self.files.clone();
        let into = files
            .spot_behind_links(address)?
            .writable(|address| FilesError::DestinationReadOnly(address.root.clone()))?
            .fit_for_something_new()?;

        if into
            .stat()?
            .is_some_and(|stat| kind(&stat) == FileType::Directory)
        {
            return Err(FilesError::AlreadyExists(address.to_string()));
        }

        self.file.sync_all().map_err(failed())?;

        let settling = if self.scratch.folder().stat().st_dev == into.folder.stat().st_dev {
            self.scratch
        } else {
            let size = self.file.metadata().map_err(failed())?.len();
            let arrived = self.scratch.folder();
            let (beside, mut file) = files.scratch_file(&into.folder).map_err(failed())?;

            let again = arrived
                .open_below(self.scratch.name())
                .and_then(|scratch: Handle| scratch.read())
                .map_err(failed())?;

            files.pour(
                &again,
                size,
                &mut file,
                Some(&into.folder),
                &address.to_string(),
            )?;
            file.sync_all().map_err(failed())?;

            beside
        };

        let _unheld = files.unheld(&[&into]).map_err(as_an_upload)?;

        settling.become_the(&into, &files).map_err(failed())?;

        Ok(files.changed(Action::CreateFile, &into, None))
    }
}

impl AsFd for Upload {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.file.as_fd()
    }
}

impl Debug for Upload {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Upload")
            .field("scratch", &self.scratch)
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

fn as_an_upload(refusal: FilesError) -> FilesError {
    match refusal {
        FilesError::InUse => FilesError::Loaded,
        other => other,
    }
}

fn in_hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");

        text
    })
}
