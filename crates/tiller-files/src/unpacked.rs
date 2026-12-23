use rustix::fs::{AtFlags, FileType};

use crate::{
    Action, Address, Change, Files, FilesError, RelativePath, draft::Draft, files::Found,
    handle::kind, is_packaged_gcode, listing::GCODE_ROOT, ours::Step, spot::Spot,
};

#[derive(Debug)]
pub struct Unpacked {
    pub gcode: Change,
    pub package_stayed: Option<FilesError>,
}

impl Files {
    pub fn unpack_in_place(&self, path: &RelativePath) -> Result<Option<Unpacked>, FilesError> {
        let address = Address::new(GCODE_ROOT, path.clone());
        let read_only = |address: &Address| FilesError::DestinationReadOnly(address.root.clone());

        if !is_packaged_gcode(path) {
            return Err(FilesError::NotAFile(address.to_string()));
        }

        let Some(found) = self.package_at(&address)? else {
            return Ok(None);
        };

        let package = self.spot(&address)?.writable(read_only)?;

        if !self.is_settled(&package) {
            return Ok(None);
        }

        let into = self
            .spot_behind_links(&Address::new(GCODE_ROOT, path.with_extension("gcode")))?
            .writable(read_only)?
            .fit_for_something_new()?;

        let there_before = into.stat()?;

        if there_before.is_some_and(|stat| kind(&stat) == FileType::Directory) {
            return Err(FilesError::AlreadyExists(into.address.to_string()));
        }

        drop(self.unheld(&[&package, &into])?);

        let name = address.to_string();
        let packed = found.handle.read().map_err(FilesError::at(&name))?;

        let Draft { scratch, file, .. } = self.unpack(&packed, &into.folder, &name)?;

        file.sync_all().map_err(FilesError::at(&name))?;

        let _unheld = self.unheld(&[&package, &into])?;

        let is_the_same = self
            .package_at(&address)?
            .is_some_and(|now| is_unchanged(&now, &found));

        if !is_the_same {
            return Ok(None);
        }

        scratch
            .become_the(&into, self)
            .map_err(FilesError::at(into.address.to_string()))?;

        let package_stayed = self.drop_the_package(&package).err();

        let gcode = if package_stayed.is_none() {
            self.changed(Action::MoveFile, &into, Some(address))
        } else if there_before.is_some() {
            self.changed(Action::ModifyFile, &into, None)
        } else {
            self.changed(Action::CreateFile, &into, None)
        };

        Ok(Some(Unpacked {
            gcode,
            package_stayed,
        }))
    }

    fn package_at(&self, address: &Address) -> Result<Option<Found>, FilesError> {
        Ok(self.find(address)?.filter(|found| found.handle.is_file()))
    }

    fn is_settled(&self, spot: &Spot) -> bool {
        let real = spot.real();
        let now = self.look(&real);

        self.known.lock().as_ref().is_none_or(|known| {
            known
                .get(&real)
                .zip(now)
                .is_some_and(|(told, now)| now.is_unchanged_since(told))
        })
    }

    fn drop_the_package(&self, package: &Spot) -> Result<(), FilesError> {
        let removed = self.as_ours(Step::Removed(package.real()), || {
            package.unlink(AtFlags::empty())
        });

        match removed {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                Err(FilesError::at(package.address.to_string())(error))
            }

            _gone => {
                let _ = package.folder.sync();

                Ok(())
            }
        }
    }
}

fn is_unchanged(now: &Found, before: &Found) -> bool {
    now.handle.identity() == before.handle.identity() && now.info() == before.info()
}
