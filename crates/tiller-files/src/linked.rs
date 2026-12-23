use std::path::{Path, PathBuf};

use crate::{
    FilesError, Reserved, Root,
    places::{EVERYTHING, as_far_as_it_exists},
    standing::{GIT, is_git},
};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Linked {
    folders: Vec<PathBuf>,
    missing: Vec<PathBuf>,
}

impl Linked {
    pub fn apart_from(
        folders: &[PathBuf],
        roots: &[Root],
        reserved: &[Reserved],
        never_held: &[&Path],
    ) -> Result<Self, FilesError> {
        let kept_apart = never_held
            .iter()
            .copied()
            .chain(roots.iter().map(Root::folder))
            .chain(reserved.iter().map(|reserved| &*reserved.path))
            .chain([Path::new(EVERYTHING)])
            .map(|place| (place, as_far_as_it_exists(place)))
            .collect::<Vec<_>>();

        let mut linked = Self::default();

        for folder in folders {
            let real = as_far_as_it_exists(folder);

            if let Some(reserved) = reservation_of(&real, reserved) {
                return Err(FilesError::LinkedIsReserved {
                    folder: folder.clone(),
                    reserved,
                });
            }

            if let Some((holds, _)) = kept_apart.iter().find(|(_, held)| held.starts_with(&real)) {
                return Err(FilesError::LinkedHoldsTooMuch {
                    folder: folder.clone(),
                    holds: (*holds).to_owned(),
                });
            }

            if !real.is_dir() {
                linked.missing.push(folder.clone());
            }

            if real.is_dir() || !real.exists() {
                linked.folders.push(real);
            }
        }

        Ok(linked)
    }

    pub fn missing(&self) -> impl Iterator<Item = FilesError> {
        self.missing.iter().cloned().map(FilesError::LinkedMissing)
    }

    pub(crate) fn may_lead_to(&self, real: &Path) -> bool {
        self.folders.iter().any(|folder| real.starts_with(folder))
    }
}

fn reservation_of(real: &Path, reserved: &[Reserved]) -> Option<String> {
    reserved
        .iter()
        .find(|reserved| real.starts_with(as_far_as_it_exists(&reserved.path)))
        .map(|reserved| reserved.name.clone())
        .or_else(|| real.iter().any(is_git).then(|| GIT.to_owned()))
}
