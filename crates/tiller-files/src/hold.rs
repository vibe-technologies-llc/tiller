use std::{
    collections::BTreeMap,
    fmt::Debug,
    path::{Path, PathBuf},
};

use crate::{Address, Files, FilesError, handle::Handle, spot::Spot};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum InUse {
    #[default]
    Nothing,
    File {
        root: String,
        path: PathBuf,
    },
    AnythingIn {
        root: String,
    },
}

pub trait Usage: Debug + Send + Sync {
    fn in_use(&self) -> InUse;
}

#[derive(Debug, Default)]
pub(crate) struct InHand {
    last_id: u64,
    places: BTreeMap<u64, Vec<Place>>,
}

#[derive(Clone, Debug)]
struct Place {
    address: Address,
    real: PathBuf,
    is_taken: bool,
}

impl Place {
    fn of(spot: &Spot) -> Self {
        Self {
            address: spot.address.clone(),
            real: spot.real(),
            is_taken: !matches!(spot.stat(), Ok(None)),
        }
    }
}

#[derive(Debug)]
enum Held {
    Nothing,
    File {
        root: String,
        path: PathBuf,
        real: Option<PathBuf>,
    },
    AnythingIn {
        root: String,
        folder: Option<PathBuf>,
    },
}

impl Held {
    fn is_touched_at(&self, place: &Place) -> bool {
        match self {
            Self::Nothing => false,

            Self::File { root, path, real } => {
                let above = place.address.path.as_path();

                let is_named = path.starts_with(above)
                    || (real.is_none() && in_lower_case(path).starts_with(in_lower_case(above)));
                let is_there = real
                    .as_deref()
                    .is_some_and(|real| real.starts_with(&place.real));

                (*root == place.address.root && is_named) || is_there
            }

            Self::AnythingIn { root, folder } => {
                let is_there = folder.as_deref().is_some_and(|folder| {
                    place.real.starts_with(folder) || folder.starts_with(&place.real)
                });

                place.is_taken && (*root == place.address.root || is_there)
            }
        }
    }
}

#[derive(Debug)]
#[must_use = "a start may come between once it is dropped"]
pub(crate) struct Unheld<'a> {
    files: &'a Files,
    id: u64,
}

impl Drop for Unheld<'_> {
    fn drop(&mut self) {
        self.files.in_hand.lock().places.remove(&self.id);
    }
}

impl Files {
    pub fn refuse_if_in_hand(&self, address: &Address) -> Result<(), FilesError> {
        let in_hand = self
            .in_hand
            .lock()
            .places
            .values()
            .flatten()
            .cloned()
            .collect::<Vec<_>>();

        if in_hand.is_empty() {
            return Ok(());
        }

        let wanted = self.held(InUse::File {
            root: address.root.clone(),
            path: address.path.as_path().to_owned(),
        });

        refuse_if_touched(&wanted, &in_hand)
    }

    pub(crate) fn refuse_if_in_use(&self, address: &Address) -> Result<(), FilesError> {
        match self.spot_behind_links(address) {
            Ok(spot) => refuse_if_touched(&self.held(self.usage.in_use()), &[Place::of(&spot)]),
            Err(_) => Ok(()),
        }
    }

    pub(crate) fn unheld(&self, spots: &[&Spot]) -> Result<Unheld<'_>, FilesError> {
        let places = spots.iter().map(|spot| Place::of(spot)).collect::<Vec<_>>();

        let unheld = self.take_in_hand(places.clone());

        refuse_if_touched(&self.held(self.usage.in_use()), &places)?;

        Ok(unheld)
    }

    fn take_in_hand(&self, places: Vec<Place>) -> Unheld<'_> {
        let mut in_hand = self.in_hand.lock();

        in_hand.last_id += 1;

        let id = in_hand.last_id;

        in_hand.places.insert(id, places);

        Unheld { files: self, id }
    }

    fn held(&self, in_use: InUse) -> Held {
        let folder_of = |root: &str| self.root(root).ok().map(|root| root.folder().to_owned());

        match in_use {
            InUse::Nothing => Held::Nothing,

            InUse::File { root, path } => Held::File {
                real: folder_of(&root)
                    .and_then(|folder| Handle::open(&folder.join(&path)).ok())
                    .map(|handle| handle.real().to_owned()),
                root,
                path,
            },

            InUse::AnythingIn { root } => Held::AnythingIn {
                folder: folder_of(&root),
                root,
            },
        }
    }
}

fn refuse_if_touched(held: &Held, places: &[Place]) -> Result<(), FilesError> {
    if places.iter().any(|place| held.is_touched_at(place)) {
        return Err(FilesError::InUse);
    }

    Ok(())
}

fn in_lower_case(path: &Path) -> PathBuf {
    path.to_string_lossy().to_lowercase().into()
}
