use std::fmt::{self, Display, Formatter};

use crate::{FilesError, RelativePath};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Address {
    pub root: String,
    pub path: RelativePath,
}

impl Address {
    pub fn new(root: impl Into<String>, path: RelativePath) -> Self {
        Self {
            root: root.into(),
            path,
        }
    }

    pub fn parse(text: &str) -> Result<Self, FilesError> {
        let whole = RelativePath::parse(text)?;

        let (root, path) = whole
            .split_first()
            .ok_or_else(|| FilesError::UnknownRoot(String::new()))?;

        Ok(Self::new(root, path))
    }

    pub(crate) fn child(&self, name: &str) -> Self {
        Self::new(&self.root, self.path.child(name))
    }

    pub(crate) fn split(&self) -> Option<(Self, &str)> {
        let name = self.path.name()?;
        let folder = self.path.parent()?;

        Some((Self::new(&self.root, folder), name))
    }
}

impl Display for Address {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        if self.path.is_empty() {
            formatter.write_str(&self.root)
        } else {
            write!(formatter, "{}/{}", self.root, self.path)
        }
    }
}
