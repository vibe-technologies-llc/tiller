use std::{io, path::PathBuf};

use thiserror::Error;
use zip::result::ZipError;

#[derive(Debug, Error)]
pub enum FilesError {
    #[error("{0:?} is not a path inside a root")]
    Escapes(String),
    #[error("the path is longer than a file system takes")]
    TooLong,
    #[error("{0:?} cannot be the name of a file")]
    UnfitName(String),
    #[error("Invalid root path ({0})")]
    UnknownRoot(String),
    #[error("the root {0} itself cannot be changed")]
    RootItself(String),
    #[error(
        "the link {0} leads out of the folders served here, and into none that `[files] linked` in tiller.toml lists"
    )]
    LeadsOut(String),
    #[error("the link {0} leads nowhere")]
    LeadsNowhere(String),
    #[error("Access to .git folders is forbidden")]
    Git,
    #[error("Access to file {file} forbidden by reserved path '{reserved}'")]
    Reserved { file: String, reserved: String },
    #[error(
        "{} cannot be in `[files] linked`, since it holds {}",
        folder.display(),
        holds.display()
    )]
    LinkedHoldsTooMuch { folder: PathBuf, holds: PathBuf },
    #[error(
        "{} cannot be in `[files] linked`, since it lies in the reserved path '{reserved}'",
        folder.display()
    )]
    LinkedIsReserved { folder: PathBuf, reserved: String },
    #[error("there is no folder {} yet, which `[files] linked` lists", .0.display())]
    LinkedMissing(PathBuf),
    #[error("there is no Klipper in {}", .0.display())]
    NotKlipper(PathBuf),
    #[error("{} holds more than Klipper", .0.display())]
    MoreThanKlipper(PathBuf),
    #[error("{} is not a log of Klipper's", .0.display())]
    NotKlippersLog(PathBuf),
    #[error("No file at {} exists, cannot perform rollover", .0.display())]
    NoKlippersLog(PathBuf),
    #[error("File currently in use")]
    InUse,
    #[error("File is loaded, upload not permitted")]
    Loaded,
    #[error("File {0} does not exist")]
    Missing(String),
    #[error("{file} is larger than {limit} bytes")]
    TooLargeToRead { file: String, limit: u64 },
    #[error("{0} was changed meanwhile")]
    ChangedMeanwhile(String),
    #[error("Directory does not exist ({0})")]
    FolderMissing(String),
    #[error("Invalid file path: {0}")]
    NotAFile(String),
    #[error("{0} exists already")]
    AlreadyExists(String),
    #[error("Directory not empty: {0}")]
    NotEmpty(String),
    #[error("{0} cannot be put into itself")]
    IntoItself(String),
    #[error("Destination path is read-only: {0}")]
    DestinationReadOnly(String),
    #[error("Source path is read-only, cannot move: {0}")]
    SourceReadOnly(String),
    #[error("Operation Not Supported")]
    FolderReadOnly,
    #[error("Path not available for DELETE: {0}")]
    NotDeletable(String),
    #[error("At least one file or directory must be specified")]
    NothingToArchive,
    #[error("File checksum mismatch: expected {expected}, calculated {calculated}")]
    ChecksumMismatch {
        expected: String,
        calculated: String,
    },
    #[error("{name} is not a package that can be read")]
    PackageUnreadable {
        name: String,
        #[source]
        source: ZipError,
    },
    #[error("{0} lists more than a package has a use for")]
    PackageIndexTooLarge(String),
    #[error("{0} holds no 3D/model.gcode")]
    PackageWithoutModel(String),
    #[error("{name} is damaged")]
    PackageDamaged {
        name: String,
        #[source]
        source: io::Error,
    },
    #[error("{name} unpacks to more than {limit} bytes")]
    PackageTooLarge { name: String, limit: u64 },
    #[error("only the changes in {watched} folders are noticed, no more can be watched")]
    OutOfWatches { watched: usize },
    #[error("there is more than the {limit} files and folders changes are noticed in")]
    TooMuchToWatch { limit: usize },
    #[error("changes made elsewhere cannot be noticed")]
    Unwatchable(#[source] io::Error),
    #[error("there is not enough room left on the disk")]
    NoRoom,
    #[error("tillerd has no permission to do this with {}", .0.display())]
    NotPermitted(PathBuf),
    #[error("the archive could not be written")]
    Archive(#[source] ZipError),
    #[error("{} could not be reached", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}

impl FilesError {
    pub(crate) fn at(path: impl Into<PathBuf>) -> impl FnOnce(io::Error) -> Self {
        move |source| match source.kind() {
            io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => Self::NoRoom,
            io::ErrorKind::InvalidFilename => Self::TooLong,

            io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem => {
                Self::NotPermitted(path.into())
            }

            _ => Self::Io {
                path: path.into(),
                source,
            },
        }
    }
}
