use std::{fs::Permissions, io::Read as _, os::unix::fs::PermissionsExt as _, path::Path};

use rustix::{
    fs::{self, AtFlags, FileType, Stat, accessat},
    io::Errno,
};

use crate::{
    Action, Address, Change, Files, FilesError, RelativePath, handle::kind, ours::Step,
    places::as_far_as_it_exists, scratch::Scratch, spot::Spot,
};

const PERMISSION_BITS: u32 = 0o7777;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rewrite {
    pub address: Address,
    pub before: Option<Vec<u8>>,
    pub after: Vec<u8>,
    pub copy: Option<Address>,
}

struct Staged {
    rewrite: Rewrite,
    into: Spot,
    draft: Scratch,
    copy: Option<(Spot, Scratch)>,
}

impl Files {
    pub fn read_whole(
        &self,
        address: &Address,
        at_most: u64,
    ) -> Result<Option<Vec<u8>>, FilesError> {
        let failed = || FilesError::at(address.to_string());

        let Some(found) = self.find(address)? else {
            return Ok(None);
        };

        if !found.handle.is_file() {
            return Err(FilesError::NotAFile(address.to_string()));
        }

        let mut bytes = Vec::new();

        found
            .handle
            .read()
            .map_err(failed())?
            .take(at_most.saturating_add(1))
            .read_to_end(&mut bytes)
            .map_err(failed())?;

        if bytes.len() as u64 > at_most {
            return Err(FilesError::TooLargeToRead {
                file: address.to_string(),
                limit: at_most,
            });
        }

        Ok(Some(bytes))
    }

    pub fn names_in(&self, folder: &Address) -> Result<Vec<String>, FilesError> {
        let Some(found) = self.find(folder)?.filter(|found| found.handle.is_folder()) else {
            return Ok(Vec::new());
        };

        let names = found
            .handle
            .names()
            .map_err(FilesError::at(folder.to_string()))?;

        Ok(names
            .into_iter()
            .filter_map(|name| name.into_string().ok())
            .collect())
    }

    pub fn is_taken(&self, address: &Address) -> Result<bool, FilesError> {
        Ok(self.spot(address)?.stat()?.is_some())
    }

    pub fn path_inside(&self, root: &str, absolute: &Path) -> Option<RelativePath> {
        let root = self.root(root).ok()?;
        let real = as_far_as_it_exists(absolute.parent()?).join(absolute.file_name()?);

        RelativePath::parse(real.strip_prefix(root.folder()).ok()?.to_str()?).ok()
    }

    pub fn refuse_unless_replaceable(&self, address: &Address) -> Result<(), FilesError> {
        self.replaceable(address).map(drop)
    }

    pub fn rewrite(&self, rewrites: Vec<Rewrite>) -> Result<Vec<Change>, FilesError> {
        let staged = rewrites
            .into_iter()
            .map(|rewrite| self.stage_rewrite(rewrite))
            .collect::<Result<Vec<_>, _>>()?;

        let _one_at_a_time = self.rewriting.lock();

        for Staged { rewrite, .. } in &staged {
            let at_most = rewrite.before.as_ref().map_or(0, Vec::len) as u64;

            if !matches!(self.read_whole(&rewrite.address, at_most), Ok(now) if now == rewrite.before)
            {
                return Err(FilesError::ChangedMeanwhile(rewrite.address.to_string()));
            }
        }

        let mut kept = Vec::new();
        let mut waiting = Vec::new();

        for Staged {
            rewrite,
            into,
            draft,
            copy,
        } in staged
        {
            if let Some((spot, copy)) = copy {
                if let Err(error) = self.put_beside(&spot, copy) {
                    self.take_back(&kept);

                    return Err(error);
                }

                kept.push(spot);
            }

            waiting.push((rewrite, into, draft));
        }

        let mut changes = kept
            .iter()
            .map(|spot| self.changed(Action::CreateFile, spot, None))
            .collect::<Vec<_>>();

        for (rewrite, into, draft) in waiting {
            let _unheld = self.unheld(&[&into])?;

            draft
                .become_the(&into, self)
                .map_err(FilesError::at(rewrite.address.to_string()))?;

            let action = match rewrite.before {
                Some(_) => Action::ModifyFile,
                None => Action::CreateFile,
            };

            changes.push(self.changed(action, &into, None));
        }

        Ok(changes)
    }

    fn replaceable(&self, address: &Address) -> Result<Spot, FilesError> {
        let failed = || FilesError::at(address.to_string());

        let spot = self
            .spot_behind_links(address)?
            .writable(|address| FilesError::DestinationReadOnly(address.to_string()))?
            .fit_for_something_new()?;

        let may = |name: &Path, access| match accessat(&spot.folder, name, access, AtFlags::EACCESS)
        {
            Err(Errno::NOENT) | Ok(()) => Ok(()),
            Err(error) => Err(failed()(error.into())),
        };

        may(Path::new("."), fs::Access::WRITE_OK | fs::Access::EXEC_OK)?;
        may(Path::new(&spot.name), fs::Access::WRITE_OK)?;

        match spot.stat()? {
            Some(stat) if kind(&stat) != FileType::RegularFile => {
                Err(FilesError::NotAFile(address.to_string()))
            }

            _ => Ok(spot),
        }
    }

    fn stage_rewrite(&self, rewrite: Rewrite) -> Result<Staged, FilesError> {
        let into = self.replaceable(&rewrite.address)?;
        let before = into.stat()?;

        let copy = match (&rewrite.copy, &rewrite.before) {
            (Some(copy), Some(contents)) => {
                let spot = self
                    .spot(copy)?
                    .writable(|address| FilesError::DestinationReadOnly(address.to_string()))?
                    .fit_for_something_new()?;
                let draft = self.drafted(&spot, contents, before.as_ref())?;

                Some((spot, draft))
            }

            _ => None,
        };

        let draft = self.drafted(&into, &rewrite.after, before.as_ref())?;

        Ok(Staged {
            rewrite,
            into,
            draft,
            copy,
        })
    }

    fn drafted(
        &self,
        spot: &Spot,
        contents: &[u8],
        like: Option<&Stat>,
    ) -> Result<Scratch, FilesError> {
        let name = spot.address.to_string();
        let failed = || FilesError::at(name.clone());

        let mut draft = self.draft(&spot.folder, &name)?;

        self.add_to(&mut draft, contents, &name)?;

        if let Some(stat) = like {
            draft
                .file
                .set_permissions(Permissions::from_mode(stat.st_mode & PERMISSION_BITS))
                .map_err(failed())?;
        }

        draft.file.sync_all().map_err(failed())?;

        Ok(draft.scratch)
    }

    fn put_beside(&self, spot: &Spot, copy: Scratch) -> Result<(), FilesError> {
        if spot.stat()?.is_some() {
            return Err(FilesError::AlreadyExists(spot.address.to_string()));
        }

        copy.become_the(spot, self)
            .map_err(FilesError::at(spot.address.to_string()))
    }

    fn take_back(&self, copies: &[Spot]) {
        for copy in copies {
            let _ = self.as_ours(Step::Removed(copy.real()), || copy.unlink(AtFlags::empty()));
        }
    }
}
