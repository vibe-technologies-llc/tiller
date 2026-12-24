use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    ReadOnly,
    ReadWrite,
}

impl Access {
    pub(crate) fn limited_to(self, other: Self) -> Self {
        match (self, other) {
            (Self::ReadWrite, Self::ReadWrite) => Self::ReadWrite,
            _ => Self::ReadOnly,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Root {
    name: String,
    folder: PathBuf,
    access: Access,
    is_made: bool,
}

impl Root {
    pub fn new(name: impl Into<String>, folder: impl Into<PathBuf>, access: Access) -> Self {
        Self {
            name: name.into(),
            folder: folder.into(),
            access,
            is_made: access == Access::ReadWrite,
        }
    }

    #[must_use]
    pub fn made_if_missing(self) -> Self {
        Self {
            is_made: true,
            ..self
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

    pub(crate) fn is_made_if_missing(&self) -> bool {
        self.is_made
    }

    pub(crate) fn settled_at(self, folder: PathBuf) -> Self {
        Self { folder, ..self }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reserved {
    pub name: String,
    pub path: PathBuf,
}

impl Reserved {
    pub fn new(name: impl Into<String>, path: impl Into<PathBuf>) -> Self {
        Self {
            name: name.into(),
            path: path.into(),
        }
    }
}
