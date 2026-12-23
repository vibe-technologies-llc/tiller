use std::{collections::HashSet, future::pending};

use tiller_files::{FilesError, InUse, ListedFile, RelativePath, Unpacked, Usage as _};
use tokio::time::sleep;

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
pub struct Packages {
    refused: HashSet<Package>,
    left_while: Option<InUse>,
}

impl Packages {
    fn not_refused_yet(&mut self, there: Vec<ListedFile>) -> Vec<Package> {
        let there = there.into_iter().map(Package::of).collect::<Vec<_>>();
        let present = there.iter().collect::<HashSet<_>>();

        self.refused.retain(|refused| present.contains(refused));

        there
            .into_iter()
            .filter(|package| !self.refused.contains(package))
            .collect()
    }

    pub async fn may_be_unpacked(&mut self, app: &App) {
        let Some(in_use) = &self.left_while else {
            return pending().await;
        };

        while app.print().in_use() == *in_use {
            sleep(app.limits().look_for_a_print_every).await;
        }

        self.left_while = None;
    }
}

pub async fn unpack(
    app: &App,
    there: Vec<ListedFile>,
    packages: &mut Packages,
) -> Vec<RelativePath> {
    let mut unpacked = Vec::new();
    let in_use = app.print().in_use();

    packages.left_while = None;

    for package in packages.not_refused_yet(there) {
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
                    packages.refused.insert(package);
                }
            }

            Err(ApiError::Files(FilesError::InUse)) => {
                tracing::info!(
                    package = %package.path,
                    "a package stays packed, the file it holds is in use"
                );
                packages.left_while = Some(in_use.clone());
            }

            Err(error) => {
                tracing::warn!(%error, package = %package.path, "a package stays packed");
                packages.refused.insert(package);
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
        let mut packages = Packages::default();

        let tried = packages.not_refused_yet(vec![listed("a.ufp", 1), listed("b.ufp", 1)]);

        packages.refused.extend(tried.clone());

        let again = packages.not_refused_yet(vec![listed("a.ufp", 1), listed("b.ufp", 2)]);

        assert_eq!(tried.len(), 2);
        assert_eq!(again, [Package::of(listed("b.ufp", 2))]);
        assert_eq!(
            packages.refused,
            HashSet::from([Package::of(listed("a.ufp", 1))])
        );
    }
}
