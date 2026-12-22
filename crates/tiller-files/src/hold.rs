use std::path::{Path, PathBuf};

use parking_lot::RwLockReadGuard;

use crate::{Address, Files, FilesError, spot::Spot};

#[derive(Debug)]
pub struct Held {
    address: Address,
    real: Option<PathBuf>,
}

impl Held {
    fn is_at_or_below(&self, spot: &Spot) -> bool {
        let named = self.address.root == spot.address.root
            && self
                .address
                .path
                .as_path()
                .starts_with(spot.address.path.as_path());

        let there = self
            .real
            .as_deref()
            .is_some_and(|real: &Path| real.starts_with(spot.real()));

        named || there
    }
}

pub(crate) type Unheld<'a> = RwLockReadGuard<'a, Option<Held>>;

impl Files {
    pub fn hold_while_printing(&self, address: Address) {
        let real = self
            .find(&address)
            .ok()
            .flatten()
            .map(|found| found.handle.real().to_owned());

        *self.held.write() = Some(Held { address, real });
    }

    pub fn release(&self) {
        *self.held.write() = None;
    }

    pub(crate) fn unheld(&self, spots: &[&Spot]) -> Result<Unheld<'_>, FilesError> {
        let held = self.held.read();

        if held
            .as_ref()
            .is_some_and(|held| spots.iter().any(|spot| held.is_at_or_below(spot)))
        {
            return Err(FilesError::InUse);
        }

        Ok(held)
    }
}
