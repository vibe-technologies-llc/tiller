use std::{
    ffi::{OsStr, OsString},
    fs::{self, File},
    io,
    os::{
        fd::{AsFd, AsRawFd as _, BorrowedFd, OwnedFd},
        unix::ffi::{OsStrExt as _, OsStringExt as _},
    },
    path::{Path, PathBuf},
};

use rustix::{
    fs::{
        AtFlags, CWD, Dir, FileType, Mode, OFlags, RenameFlags, Stat, fstat, openat, renameat,
        renameat_with, statat, syncfs, unlinkat,
    },
    io::Errno,
};

const ONLY_A_PLACE: OFlags = OFlags::PATH.union(OFlags::CLOEXEC);
const A_FOLDER: OFlags = OFlags::RDONLY
    .union(OFlags::DIRECTORY)
    .union(OFlags::CLOEXEC);

const A_NEW_FILE: OFlags = OFlags::RDWR
    .union(OFlags::CREATE)
    .union(OFlags::EXCL)
    .union(OFlags::CLOEXEC);

const FOR_READING_AND_WRITING: Mode = Mode::RUSR
    .union(Mode::WUSR)
    .union(Mode::RGRP)
    .union(Mode::WGRP)
    .union(Mode::ROTH)
    .union(Mode::WOTH);

#[derive(Debug)]
pub struct Handle {
    descriptor: OwnedFd,
    real: PathBuf,
    stat: Stat,
}

impl Handle {
    pub fn open(path: &Path) -> io::Result<Self> {
        Self::at(CWD, path)
    }

    pub fn open_below(&self, path: impl AsRef<Path>) -> io::Result<Self> {
        Self::at(self.as_fd(), path.as_ref())
    }

    fn at(folder: BorrowedFd<'_>, path: &Path) -> io::Result<Self> {
        let path = if path.as_os_str().is_empty() {
            Path::new(".")
        } else {
            path
        };

        let descriptor = openat(folder, path, ONLY_A_PLACE, Mode::empty())?;

        Ok(Self {
            real: fs::read_link(through_proc(&descriptor))?,
            stat: fstat(&descriptor)?,
            descriptor,
        })
    }

    pub fn real(&self) -> &Path {
        &self.real
    }

    pub fn stat(&self) -> &Stat {
        &self.stat
    }

    pub fn is_folder(&self) -> bool {
        kind(&self.stat) == FileType::Directory
    }

    pub fn is_file(&self) -> bool {
        kind(&self.stat) == FileType::RegularFile
    }

    pub fn identity(&self) -> Identity {
        Identity::of(&self.stat)
    }

    pub fn read(&self) -> io::Result<File> {
        File::open(through_proc(&self.descriptor))
    }

    pub fn create(&self, name: &OsStr) -> io::Result<File> {
        let file = openat(&self.descriptor, name, A_NEW_FILE, FOR_READING_AND_WRITING)?;

        Ok(File::from(file))
    }

    pub fn path_of(&self, name: impl AsRef<Path>) -> PathBuf {
        through_proc(&self.descriptor).join(name)
    }

    pub fn names(&self) -> io::Result<Vec<OsString>> {
        let folder = openat(&self.descriptor, ".", A_FOLDER, Mode::empty())?;

        Dir::new(folder)?
            .map(|entry| Ok(OsString::from_vec(entry?.file_name().to_bytes().to_vec())))
            .filter(|name| !matches!(name, Ok(name) if matches!(name.as_bytes(), b"." | b"..")))
            .collect()
    }

    pub fn stat_of(&self, name: &OsStr) -> io::Result<Option<Stat>> {
        match statat(&self.descriptor, name, AtFlags::SYMLINK_NOFOLLOW) {
            Ok(stat) => Ok(Some(stat)),
            Err(Errno::NOENT) => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    pub fn rename(&self, name: &str, to: &Self, new_name: &str) -> io::Result<()> {
        Ok(renameat(self, name, to, new_name)?)
    }

    pub fn rename_to_a_new_name(&self, name: &OsStr, new_name: &OsStr) -> io::Result<()> {
        Ok(renameat_with(
            self,
            name,
            self,
            new_name,
            RenameFlags::NOREPLACE,
        )?)
    }

    pub fn unlink(&self, name: &str, flags: AtFlags) -> io::Result<()> {
        Ok(unlinkat(self, name, flags)?)
    }

    pub fn sync(&self) -> io::Result<()> {
        File::from(openat(&self.descriptor, ".", A_FOLDER, Mode::empty())?).sync_all()
    }

    pub fn sync_the_disk(&self) -> io::Result<()> {
        syncfs(openat(&self.descriptor, ".", A_FOLDER, Mode::empty())?)?;

        Ok(())
    }
}

impl AsFd for Handle {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.descriptor.as_fd()
    }
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub struct Identity {
    device: u64,
    inode: u64,
}

impl Identity {
    pub fn of(stat: &Stat) -> Self {
        Self {
            device: stat.st_dev,
            inode: stat.st_ino,
        }
    }
}

pub fn kind(stat: &Stat) -> FileType {
    FileType::from_raw_mode(stat.st_mode)
}

pub fn is_missing(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
    )
}

pub fn is_endless(error: &io::Error) -> bool {
    Errno::from_io_error(error) == Some(Errno::LOOP)
}

fn through_proc(descriptor: &impl AsFd) -> PathBuf {
    PathBuf::from(format!("/proc/self/fd/{}", descriptor.as_fd().as_raw_fd()))
}
