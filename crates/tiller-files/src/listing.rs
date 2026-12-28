use std::{collections::HashSet, ffi::OsStr, io};

use rustix::fs::FileType;

use crate::{
    Access, Address, DiskUse, Files, FilesError, ItemInfo, RelativePath, Root,
    files::Found,
    handle::{Handle, Identity, is_endless, is_missing, kind},
    scratch::is_scratch,
    standing::Standing,
};

pub(crate) const GCODE_ROOT: &str = "gcodes";
pub(crate) const GCODE_EXTENSIONS: [&str; 5] = ["gcode", "g", "gco", "ufp", "nc"];
const PACKAGED_GCODE: &str = "ufp";

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub name: String,
    pub info: ItemInfo,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Listing {
    pub folders: Vec<Entry>,
    pub files: Vec<Entry>,
    pub disk: DiskUse,
    pub root: Root,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ListedFile {
    pub path: RelativePath,
    pub info: ItemInfo,
}

pub(crate) struct Seen {
    pub name: String,
    pub info: ItemInfo,
    pub is_folder: bool,
    pub is_open: bool,
    pub identity: Identity,
}

pub fn is_gcode(path: &RelativePath) -> bool {
    path.as_path()
        .extension()
        .and_then(OsStr::to_str)
        .is_some_and(|extension| {
            GCODE_EXTENSIONS
                .iter()
                .any(|known| extension.eq_ignore_ascii_case(known))
        })
}

pub fn is_readable_gcode(path: &RelativePath) -> bool {
    is_gcode(path) && !is_packaged_gcode(path)
}

pub fn is_packaged_gcode(path: &RelativePath) -> bool {
    path.as_path()
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case(PACKAGED_GCODE))
}

impl Files {
    pub fn look_at_root(&self, name: &str) -> Result<ItemInfo, FilesError> {
        Ok(self
            .folder(&Address::new(name, RelativePath::default()))?
            .info())
    }

    pub fn list_folder(&self, address: &Address) -> Result<Listing, FilesError> {
        let folder = self.folder(address)?;

        let (folders, files) = self
            .look_into(&folder, address)?
            .into_iter()
            .partition::<Vec<_>, _>(|seen| seen.is_folder);

        let entries = |seen: Vec<Seen>| {
            seen.into_iter()
                .map(|Seen { name, info, .. }| Entry { name, info })
                .collect()
        };

        Ok(Listing {
            folders: entries(folders),
            files: entries(files),
            disk: DiskUse::around(&folder.handle).map_err(FilesError::at(address.to_string()))?,
            root: self.root(&address.root)?,
        })
    }

    pub fn list_root(&self, name: &str) -> Result<Vec<ListedFile>, FilesError> {
        let mut listed = Vec::new();

        self.walk(
            &Address::new(name, RelativePath::default()),
            |address, _, seen| {
                if name != GCODE_ROOT || is_gcode(&address.path) {
                    listed.push(ListedFile {
                        path: address.path,
                        info: seen.info,
                    });
                }

                Ok(())
            },
        )?;

        listed.sort_by_cached_key(|file| file.path.to_string().to_lowercase());

        Ok(listed)
    }

    pub(crate) fn walk(
        &self,
        top: &Address,
        visit: impl FnMut(Address, &Handle, &Seen) -> Result<(), FilesError>,
    ) -> Result<(), FilesError> {
        self.walk_telling_of_the_lost(top, |_| Ok(()), visit)
    }

    pub(crate) fn walk_telling_of_the_lost(
        &self,
        top: &Address,
        lost: impl Fn(&Address) -> Result<(), FilesError>,
        mut visit: impl FnMut(Address, &Handle, &Seen) -> Result<(), FilesError>,
    ) -> Result<(), FilesError> {
        let mut visited = HashSet::from([self.folder(top)?.handle.identity()]);
        let mut waiting = vec![top.clone()];

        while let Some(address) = waiting.pop() {
            let Ok(folder) = self.folder(&address) else {
                lost(&address)?;
                continue;
            };

            for seen in self.look_into(&folder, &address)? {
                let below = address.child(&seen.name);

                if !seen.is_folder {
                    visit(below, &folder.handle, &seen)?;
                } else if seen.is_open && visited.insert(seen.identity) {
                    waiting.push(below);
                }
            }
        }

        Ok(())
    }

    fn look_into(&self, folder: &Found, address: &Address) -> Result<Vec<Seen>, FilesError> {
        let names = folder
            .handle
            .names()
            .map_err(FilesError::at(address.to_string()))?;

        let mut seen = names
            .iter()
            .filter(|name| !is_scratch(name))
            .filter_map(|name| name.to_str())
            .filter_map(|name| {
                self.look_at(&folder.handle, folder.access, name)
                    .transpose()
            })
            .collect::<Result<Vec<_>, _>>()
            .map_err(FilesError::at(address.to_string()))?;

        seen.sort_by_cached_key(|seen| seen.name.to_lowercase());

        Ok(seen)
    }

    pub(crate) fn look_at(
        &self,
        folder: &Handle,
        access: Access,
        name: &str,
    ) -> io::Result<Option<Seen>> {
        let Some(mut stat) = folder.stat_of(name.as_ref())? else {
            return Ok(None);
        };

        let mut real = folder.real().join(name);

        if kind(&stat) == FileType::Symlink {
            match folder.open_below(name) {
                Ok(target) => {
                    stat = *target.stat();
                    target.real().clone_into(&mut real);
                }

                Err(error)
                    if is_missing(&error)
                        || is_endless(&error)
                        || error.kind() == io::ErrorKind::PermissionDenied =>
                {
                    return Ok(None);
                }

                Err(error) => return Err(error),
            }
        }

        let is_folder = match kind(&stat) {
            FileType::Directory => true,
            FileType::RegularFile => false,
            _ => return Ok(None),
        };

        let standing = self.standing(&real);

        Ok(Some(Seen {
            name: name.to_owned(),
            info: ItemInfo::of(&stat, standing.permissions(access)),
            is_folder,
            is_open: matches!(standing, Standing::Open(_)),
            identity: Identity::of(&stat),
        }))
    }
}
