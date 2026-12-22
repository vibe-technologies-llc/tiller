use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    ReadOnly,
    ReadWrite,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Root {
    name: String,
    folder: PathBuf,
    access: Access,
}

impl Root {
    pub fn new(name: impl Into<String>, folder: impl Into<PathBuf>, access: Access) -> Self {
        Self {
            name: name.into(),
            folder: folder.into(),
            access,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn access(&self) -> Access {
        self.access
    }
}
