use std::{
    fs::{File, OpenOptions},
    io,
    path::Path,
};

#[cfg(unix)]
const ONLY_ITS_OWNER: u32 = 0o600;

#[cfg(unix)]
pub fn create(path: &Path) -> io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt as _;

    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(ONLY_ITS_OWNER)
        .open(path)
}

#[cfg(not(unix))]
pub fn create(path: &Path) -> io::Result<File> {
    OpenOptions::new().write(true).create_new(true).open(path)
}
