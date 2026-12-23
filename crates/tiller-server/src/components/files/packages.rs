use std::collections::HashSet;

use tiller_files::{FilesError, ListedFile, RelativePath, Unpacked};

use super::announce::announce;
use crate::{ApiError, App, files::Pace};

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
struct Package {
    path: RelativePath,
    size: u64,
    modified: u64,
}

impl Package {
    fn of(file: ListedFile) -> Self {
        Self {
            path: file.path,
            size: file.info.size,
            modified: file.info.modified.to_bits(),
        }
    }
}

#[derive(Debug, Default)]
pub struct Refused(HashSet<Package>);

impl Refused {
    fn not_refused_yet(&mut self, there: Vec<ListedFile>) -> Vec<Package> {
        let there = there.into_iter().map(Package::of).collect::<Vec<_>>();
        let present = there.iter().collect::<HashSet<_>>();

        self.0.retain(|refused| present.contains(refused));

        there
            .into_iter()
            .filter(|package| !self.0.contains(package))
            .collect()
    }
}

pub async fn unpack(app: &App, there: Vec<ListedFile>, refused: &mut Refused) -> Vec<RelativePath> {
    let mut unpacked = Vec::new();

    for package in refused.not_refused_yet(there) {
        let listeners = app.clone();
        let wanted = package.path.clone();

        let done = app
            .files()
            .run(Pace::Long, move |files| {
                let Some(Unpacked {
                    gcode,
                    package_stayed,
                }) = files.unpack_in_place(&wanted)?
                else {
                    return Ok(None);
                };

                let path = gcode.address.path.clone();

                announce(&listeners, gcode);

                Ok(Some((path, package_stayed)))
            })
            .await;

        match done {
            Ok(None) => {}

            Ok(Some((path, package_stayed))) => {
                tracing::info!(package = %package.path, "unpacked a package");
                unpacked.push(path);

                if let Some(error) = package_stayed {
                    tracing::warn!(%error, package = %package.path, "an unpacked package stays");
                    refused.0.insert(package);
                }
            }

            Err(ApiError::Files(FilesError::InUse)) => {
                tracing::info!(
                    package = %package.path,
                    "a package stays packed, the file it holds is in use"
                );
            }

            Err(error) => {
                tracing::warn!(%error, package = %package.path, "a package stays packed");
                refused.0.insert(package);
            }
        }
    }

    unpacked
}

#[cfg(test)]
mod tests {
    use tiller_files::ItemInfo;

    use super::*;

    fn listed(name: &str, size: u64) -> ListedFile {
        ListedFile {
            path: RelativePath::parse(name).unwrap(),
            info: ItemInfo {
                size,
                ..ItemInfo::default()
            },
        }
    }

    #[test]
    fn a_refused_package_is_tried_again_only_once_it_is_another_and_forgotten_once_gone() {
        let mut refused = Refused::default();

        let tried = refused.not_refused_yet(vec![listed("a.ufp", 1), listed("b.ufp", 1)]);

        refused.0.extend(tried.clone());

        let again = refused.not_refused_yet(vec![listed("a.ufp", 1), listed("b.ufp", 2)]);

        assert_eq!(tried.len(), 2);
        assert_eq!(again, [Package::of(listed("b.ufp", 2))]);
        assert_eq!(refused.0, HashSet::from([Package::of(listed("a.ufp", 1))]));
    }
}
