use std::{collections::HashSet, future::pending};

use tiller_files::{FilesError, InUse, ListedFile, RelativePath, Unpacked, Usage as _};
use tokio::time::{Instant, sleep};

use super::announce::announce;
use crate::{
    ApiError, App,
    files::Pace,
    gcodes::short_of_room::{Package, ShortOfRoom},
};

#[derive(Debug, Default)]
pub struct Packages {
    refused: HashSet<Package>,
    left_while: Option<InUse>,
}

impl Packages {
    fn ones_to_try(
        &mut self,
        there: Vec<ListedFile>,
        short_of_room: &mut ShortOfRoom,
    ) -> Vec<Package> {
        let there = there.into_iter().map(Package::of).collect::<Vec<_>>();
        let present = there.iter().cloned().collect::<HashSet<_>>();

        self.refused.retain(|refused| present.contains(refused));
        short_of_room.forget_all_but(&present);

        there
            .into_iter()
            .filter(|package| !self.refused.contains(package) && !short_of_room.holds_back(package))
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

    let ones_to_try = packages.ones_to_try(there, &mut app.gcodes().short_of_room());

    packages.left_while = None;

    for package in ones_to_try {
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

            Err(ApiError::Files(FilesError::NoRoom)) => {
                tracing::warn!(
                    package = %package.path,
                    "a package stays packed until there is room on the disk"
                );
                app.gcodes().want_room_for(package);
            }

            Err(error) => {
                tracing::warn!(%error, package = %package.path, "a package stays packed");
                packages.refused.insert(package);
            }
        }
    }

    unpacked
}

pub async fn let_go_of_what_fits(app: &App) {
    let rested = app.gcodes().short_of_room().rested(Instant::now());

    for package in rested {
        let path = package.path.clone();
        let looked_at = app
            .files()
            .run(Pace::Quick, move |files| {
                files.refuse_unless_package_fits(&path)
            })
            .await;

        if matches!(looked_at, Err(ApiError::Files(FilesError::NoRoom))) {
            continue;
        }

        app.gcodes().short_of_room().let_go(&package);
        app.gcodes().look_over();
    }
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        io::{Cursor, Write as _},
        time::Duration,
    };

    use futures_util::FutureExt as _;
    use tiller_config::Config;
    use tiller_files::{ItemInfo, LEFT_FREE};
    use zip::{ZipWriter, write::SimpleFileOptions};

    use super::*;
    use crate::{Limits, Registry, files::GCODES};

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
        let mut short_of_room = ShortOfRoom::default();

        let tried = packages.ones_to_try(
            vec![listed("a.ufp", 1), listed("b.ufp", 1)],
            &mut short_of_room,
        );

        packages.refused.extend(tried.clone());

        let again = packages.ones_to_try(
            vec![listed("a.ufp", 1), listed("b.ufp", 2)],
            &mut short_of_room,
        );

        assert_eq!(tried.len(), 2);
        assert_eq!(again, [Package::of(listed("b.ufp", 2))]);
        assert_eq!(
            packages.refused,
            HashSet::from([Package::of(listed("a.ufp", 1))])
        );
    }

    #[test]
    fn a_package_short_of_room_is_left_alone_until_it_is_let_go() {
        let cube = Package::of(listed("cube.ufp", 1));
        let mut packages = Packages::default();
        let mut short_of_room = ShortOfRoom::default();

        short_of_room.add(cube.clone(), Duration::ZERO, Instant::now());

        let while_it_waits = packages.ones_to_try(vec![listed("cube.ufp", 1)], &mut short_of_room);

        short_of_room.let_go(&cube);

        let let_go = packages.ones_to_try(vec![listed("cube.ufp", 1)], &mut short_of_room);

        assert_eq!(while_it_waits, []);
        assert_eq!(let_go, [cube]);
    }

    fn package() -> Vec<u8> {
        let mut package = ZipWriter::new(Cursor::new(Vec::new()));

        package
            .start_file("/3D/model.gcode", SimpleFileOptions::default())
            .unwrap();
        package.write_all(b"G28").unwrap();

        package.finish().unwrap().into_inner()
    }

    #[tokio::test]
    async fn a_package_that_does_not_fit_is_looked_at_but_not_tried_until_it_does() {
        let home = tempfile::tempdir().unwrap();
        let mut config = Config::default();

        config.files.data = Some(home.path().join("data"));
        config.files.klipper = Some(home.path().join("klipper"));
        config.klippy.socket = Some(home.path().join("klippy.sock"));

        let limits = Limits {
            left_free_on_disk: u64::MAX,
            save_again_after: Duration::ZERO,
            ..Limits::default()
        };
        let app = App::assemble(config, Registry::default(), limits).unwrap();
        let there = || app.files().all().list_root(GCODES).unwrap();
        let mut packages = Packages::default();

        fs::write(home.path().join("data/gcodes/cube.ufp"), package()).unwrap();

        let while_full = unpack(&app, there(), &mut packages).await;

        for _ in 0..3 {
            let_go_of_what_fits(&app).await;
        }

        let is_looked_over_while_full = app.gcodes().asked_to_look_over().now_or_never();
        let is_held_back = app.gcodes().short_of_room().holds_any_back();

        app.files().all().leave_free(LEFT_FREE);
        let_go_of_what_fits(&app).await;

        let is_looked_over_with_room = app.gcodes().asked_to_look_over().now_or_never();
        let with_room = unpack(&app, there(), &mut packages).await;

        assert_eq!(while_full, []);
        assert!(is_looked_over_while_full.is_none());
        assert!(is_held_back);
        assert!(is_looked_over_with_room.is_some());
        assert_eq!(with_room, [RelativePath::parse("cube.gcode").unwrap()]);
    }
}
