use std::{
    fs,
    path::{self, Path, PathBuf},
};

use crate::{Access, Reserved, Root};

pub const EVERYTHING: &str = "/";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Places {
    pub roots: Vec<Root>,
    pub reserved: Vec<Reserved>,
}

impl Places {
    pub fn settled(
        roots: impl IntoIterator<Item = Root>,
        reserved: impl IntoIterator<Item = Reserved>,
    ) -> Self {
        Self {
            roots: roots.into_iter().filter_map(settled).collect(),
            reserved: reserved
                .into_iter()
                .map(|Reserved { name, path }| Reserved {
                    path: as_far_as_it_exists(&path),
                    name,
                })
                .collect(),
        }
    }

    pub fn reserves(&self, real: &Path) -> bool {
        self.reserved
            .iter()
            .any(|reserved| real.starts_with(&reserved.path))
    }

    pub fn is_partly_in(&self, folder: &Path) -> bool {
        let roots = self.roots.iter().map(Root::folder);
        let reserved = self.reserved.iter().map(|reserved| &*reserved.path);

        roots.chain(reserved).any(|place| place.starts_with(folder))
    }
}

fn settled(root: Root) -> Option<Root> {
    if root.access() == Access::ReadWrite && !root.folder().exists() {
        let _ = fs::create_dir(root.folder());
    }

    let folder = fs::canonicalize(root.folder()).ok()?;

    (folder.is_dir() && folder.parent().is_some()).then(|| root.settled_at(folder))
}

pub fn as_far_as_it_exists(path: &Path) -> PathBuf {
    let path = path::absolute(path).unwrap_or_else(|_| path.to_owned());

    path.ancestors()
        .find_map(|above| {
            let real = fs::canonicalize(above).ok()?;
            let missing = path.strip_prefix(above).ok()?;

            Some(real.components().chain(missing.components()).collect())
        })
        .unwrap_or(path)
}

pub fn depth(path: &Path) -> usize {
    path.components().count()
}
