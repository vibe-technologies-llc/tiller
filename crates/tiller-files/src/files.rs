use std::{
    fs, io,
    os::fd::AsFd,
    path::{Path, PathBuf},
    sync::{Arc, atomic::AtomicU64},
};

use parking_lot::{Mutex, RwLock};
use rustix::fs::{FileType, fstatvfs};

use crate::{
    Access, Address, FilesError, ItemInfo, RelativePath, Reserved, Root, Usage,
    handle::{Handle, is_endless, is_missing, kind},
    hold::InHand,
    known::Known,
    scratch::{is_scratch, name_of_this_run},
    spot::Spot,
    standing::Standing,
};

const LEFT_FREE: u64 = 64 * 1024 * 1024;
const UNPACKED_AT_MOST: u64 = 4 * 1024 * 1024 * 1024;
const GIT: &str = ".git";

#[derive(Debug)]
pub struct Files {
    roots: Vec<Root>,
    reserved: Vec<Reserved>,
    left_free: u64,
    pub(crate) unpacked_at_most: u64,
    pub(crate) usage: Arc<dyn Usage>,
    pub(crate) in_hand: Mutex<InHand>,
    pub(crate) known: Mutex<Option<Known>>,
    pub(crate) telling: RwLock<()>,
    pub(crate) run: String,
    pub(crate) scratches: AtomicU64,
}

pub(crate) struct Found {
    pub handle: Handle,
    pub access: Access,
}

impl Found {
    pub fn info(&self) -> ItemInfo {
        ItemInfo::of(self.handle.stat(), self.access.into())
    }
}

impl Files {
    pub fn open(
        roots: impl IntoIterator<Item = Root>,
        reserved: impl IntoIterator<Item = Reserved>,
        usage: Arc<dyn Usage>,
    ) -> Self {
        Self {
            roots: roots.into_iter().filter_map(settled).collect(),
            reserved: reserved
                .into_iter()
                .map(|Reserved { name, path }| Reserved {
                    path: as_far_as_it_exists(path),
                    name,
                })
                .collect(),
            left_free: LEFT_FREE,
            unpacked_at_most: UNPACKED_AT_MOST,
            usage,
            in_hand: Mutex::default(),
            known: Mutex::default(),
            telling: RwLock::default(),
            run: name_of_this_run(),
            scratches: AtomicU64::default(),
        }
    }

    #[must_use]
    pub fn leaving_free(self, bytes: u64) -> Self {
        Self {
            left_free: bytes,
            ..self
        }
    }

    #[must_use]
    pub fn unpacking_at_most(self, bytes: u64) -> Self {
        Self {
            unpacked_at_most: bytes,
            ..self
        }
    }

    pub fn roots(&self) -> &[Root] {
        &self.roots
    }

    pub fn root(&self, name: &str) -> Result<&Root, FilesError> {
        self.roots
            .iter()
            .find(|root| root.name() == name)
            .ok_or_else(|| FilesError::UnknownRoot(name.to_owned()))
    }

    pub(crate) fn find(&self, address: &Address) -> Result<Option<Found>, FilesError> {
        let root = self.root(&address.root)?;

        let handle = match Handle::open(&root.folder().join(address.path.as_path())) {
            Ok(handle) => handle,

            Err(error) if is_missing(&error) => {
                return match self.link_leading_out(address) {
                    Some(link) => Err(FilesError::LeadsOut(link)),
                    None => Ok(None),
                };
            }

            Err(error) if is_endless(&error) => {
                return Err(FilesError::LeadsNowhere(address.to_string()));
            }

            Err(error) => return Err(FilesError::at(address.to_string())(error)),
        };

        let access = self
            .admit(handle.real(), address)?
            .limited_to(root.access());

        Ok(Some(Found { handle, access }))
    }

    pub(crate) fn folder(&self, address: &Address) -> Result<Found, FilesError> {
        self.find(address)?
            .filter(|found| found.handle.is_folder())
            .ok_or_else(|| FilesError::FolderMissing(address.to_string()))
    }

    pub(crate) fn spot(&self, address: &Address) -> Result<Spot, FilesError> {
        let (folder, name) = address
            .split()
            .ok_or_else(|| FilesError::RootItself(address.root.clone()))?;

        self.spot_in(self.folder(&folder)?, address, name)
    }

    pub(crate) fn spot_in(
        &self,
        folder: Found,
        address: &Address,
        name: &str,
    ) -> Result<Spot, FilesError> {
        let spot = Spot {
            folder: folder.handle,
            name: name.into(),
            address: address.clone(),
            access: folder.access,
        };

        let access = self.admit(&spot.real(), address)?;

        Ok(Spot {
            access: access.limited_to(folder.access),
            ..spot
        })
    }

    pub(crate) fn spot_behind_links(&self, address: &Address) -> Result<Spot, FilesError> {
        let spot = self.spot(address)?;

        if !spot
            .stat()?
            .is_some_and(|stat| kind(&stat) == FileType::Symlink)
        {
            return Ok(spot);
        }

        let nowhere = || FilesError::LeadsNowhere(address.to_string());

        let target = self.find(address)?.ok_or_else(nowhere)?;
        let real = target.handle.real();
        let (folder, name) = real.parent().zip(real.file_name()).ok_or_else(nowhere)?;
        let folder = Handle::open(folder).map_err(FilesError::at(address.to_string()))?;

        let access = self
            .admit(&folder.real().join(name), address)?
            .limited_to(target.access);

        Ok(Spot {
            name: name.to_owned(),
            folder,
            address: address.clone(),
            access,
        })
    }

    pub(crate) fn standing(&self, real: &Path) -> Standing<'_> {
        let Some((root, inside)) = self
            .roots
            .iter()
            .filter_map(|root| Some((root, real.strip_prefix(root.folder()).ok()?)))
            .max_by_key(|(root, _)| depth(root.folder()))
        else {
            return Standing::Outside;
        };

        if inside.iter().any(|name| name.eq_ignore_ascii_case(GIT)) {
            return Standing::Git;
        }

        if inside.iter().any(is_scratch) {
            return Standing::Scratch;
        }

        let reserved = self
            .reserved
            .iter()
            .filter(|reserved| real.starts_with(&reserved.path))
            .find(|reserved| depth(&reserved.path) > depth(root.folder()));

        match reserved {
            Some(reserved) => Standing::Reserved(&reserved.name),
            None => Standing::Open(root.access()),
        }
    }

    pub(crate) fn admit(&self, real: &Path, address: &Address) -> Result<Access, FilesError> {
        let name = || {
            address
                .path
                .name()
                .map_or_else(|| address.root.clone(), str::to_owned)
        };

        match self.standing(real) {
            Standing::Open(access) => Ok(access),
            Standing::Git => Err(FilesError::Git),
            Standing::Scratch => Err(FilesError::UnfitName(name())),
            Standing::Outside => Err(FilesError::LeadsOut(
                self.link_leading_out(address)
                    .unwrap_or_else(|| address.to_string()),
            )),

            Standing::Reserved(reserved) => Err(FilesError::Reserved {
                file: name(),
                reserved: reserved.to_owned(),
            }),
        }
    }

    pub(crate) fn has_reserved_below(&self, real: &Path) -> Result<(), FilesError> {
        match self
            .reserved
            .iter()
            .find(|reserved| reserved.path.starts_with(real))
        {
            Some(reserved) => Err(FilesError::Reserved {
                file: reserved
                    .path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
                reserved: reserved.name.clone(),
            }),

            None => Ok(()),
        }
    }

    pub(crate) fn room_for(&self, bytes: u64, folder: impl AsFd) -> Result<(), FilesError> {
        let disk = fstatvfs(folder)
            .map_err(io::Error::from)
            .map_err(FilesError::at(PathBuf::new()))?;
        let available = disk.f_bavail.saturating_mul(disk.f_frsize);

        if available < bytes.saturating_add(self.left_free) {
            return Err(FilesError::NoRoom);
        }

        Ok(())
    }

    fn link_leading_out(&self, address: &Address) -> Option<String> {
        let root = self.root(&address.root).ok()?;
        let mut reached = Address::new(&address.root, RelativePath::default());

        for name in address.path.components() {
            reached = reached.child(name);

            let real = fs::canonicalize(root.folder().join(reached.path.as_path())).ok()?;

            if self.standing(&real) == Standing::Outside {
                return Some(reached.to_string());
            }
        }

        None
    }
}

fn settled(root: Root) -> Option<Root> {
    if root.access() == Access::ReadWrite && !root.folder().exists() {
        let _ = fs::create_dir(root.folder());
    }

    let folder = fs::canonicalize(root.folder()).ok()?;

    (folder.is_dir() && folder.parent().is_some()).then(|| root.settled_at(folder))
}

fn as_far_as_it_exists(path: PathBuf) -> PathBuf {
    let within_its_folder = || {
        let folder = fs::canonicalize(path.parent()?).ok()?;

        Some(folder.join(path.file_name()?))
    };

    fs::canonicalize(&path)
        .ok()
        .or_else(within_its_folder)
        .unwrap_or(path)
}

fn depth(path: &Path) -> usize {
    path.components().count()
}
