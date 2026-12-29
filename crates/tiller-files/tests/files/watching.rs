use std::{
    fs::{self, File},
    io::Write as _,
    os::unix::fs::symlink,
    sync::mpsc::{Receiver, channel},
    time::Duration,
};

use tiller_files::{Action, Change, Destination, FilesError, Noticed, WatchLimits, Watching};

use crate::{
    house::{House, address, destination},
    klipper::install,
    packages::{GCODE, as_cura_writes_it},
};

const PATIENCE: Duration = Duration::from_secs(20);

const LIMITS: WatchLimits = WatchLimits {
    folders: 100,
    items: 20_000,
    unsettled: 20_000,
    quiet: Duration::from_millis(25),
};

struct Watch {
    house: House,
    noticed: Receiver<Noticed>,
    marks: usize,
    _watching: Watching,
}

impl Watch {
    fn over(house: House) -> Self {
        Self::within(house, LIMITS)
    }

    fn within(house: House, limits: WatchLimits) -> Self {
        let (tell, noticed) = channel();

        let watching = house
            .files
            .watch(limits, move |noticed| {
                let _ = tell.send(noticed);
            })
            .unwrap();

        Self {
            house,
            noticed,
            marks: 0,
            _watching: watching,
        }
    }

    fn next(&self) -> Noticed {
        self.noticed.recv_timeout(PATIENCE).unwrap()
    }

    fn until_marked(&mut self) -> Vec<Change> {
        self.marks += 1;

        let name = format!("mark-{}", self.marks);
        let mut changes = Vec::new();

        fs::write(self.house.at("config").join(&name), "").unwrap();

        loop {
            match self.next() {
                Noticed::Changed(change) if change.address.path.to_string() == name => {
                    return changes;
                }

                Noticed::Changed(change) => changes.push(change),
                Noticed::WentBlind(error) => panic!("{error}"),
            }
        }
    }

    fn everything_noticed(&mut self) -> Vec<Observed> {
        let first = self.until_marked();
        let late = self.until_marked();

        first
            .into_iter()
            .chain(late)
            .map(|change| {
                (
                    change.action,
                    change.address.to_string(),
                    change.source.map(|source| source.to_string()),
                )
            })
            .collect()
    }
}

type Observed = (Action, String, Option<String>);

fn alone(action: Action, path: &str) -> Observed {
    (action, path.to_owned(), None)
}

fn moved(action: Action, from: &str, to: &str) -> Observed {
    (action, to.to_owned(), Some(from.to_owned()))
}

fn sorted(mut changes: Vec<Observed>) -> Vec<Observed> {
    changes.sort_by(|one, other| {
        one.1
            .cmp(&other.1)
            .then_with(|| one.2.cmp(&other.2))
            .then_with(|| format!("{:?}", one.0).cmp(&format!("{:?}", other.0)))
    });

    changes
}

fn is_below(path: &str, folder: &str) -> bool {
    path.strip_prefix(folder)
        .is_some_and(|rest| rest.starts_with('/'))
}

fn without_slow_deletions_below(changes: Vec<Observed>, folder: &str) -> Vec<Observed> {
    let end = changes
        .iter()
        .position(|change| *change == alone(Action::DeleteFolder, folder))
        .unwrap_or_else(|| panic!("expected DeleteFolder {folder} in {changes:?}"));

    let mut kept = Vec::new();

    for (index, change) in changes.into_iter().enumerate() {
        let is_early_child_delete = index < end
            && matches!(change.0, Action::DeleteFile | Action::DeleteFolder)
            && change.2.is_none()
            && is_below(&change.1, folder);

        if !is_early_child_delete {
            kept.push(change);
        }
    }

    kept
}

fn without_slow_creations_below(changes: Vec<Observed>, folder: &str) -> Vec<Observed> {
    let start = changes
        .iter()
        .position(|change| *change == alone(Action::CreateFolder, folder))
        .unwrap_or_else(|| panic!("expected CreateFolder {folder} in {changes:?}"));

    let mut kept = Vec::new();

    for (index, change) in changes.into_iter().enumerate() {
        let is_late_child_create = index > start
            && matches!(change.0, Action::CreateFile | Action::CreateFolder)
            && change.2.is_none()
            && is_below(&change.1, folder);

        if !is_late_child_create {
            kept.push(change);
        }
    }

    kept
}

fn without_early(mut changes: Vec<Observed>, early: &Observed, before: &Observed) -> Vec<Observed> {
    if let Some(end) = changes.iter().position(|change| change == before)
        && let Some(at) = changes[..end].iter().position(|change| change == early)
    {
        changes.remove(at);
    }

    changes
}

#[test]
fn what_others_do_to_files_is_told_once_each() {
    let house = House::build();

    house.put("gcodes/edited.gcode", "G28");
    house.put("gcodes/old name.gcode", "G28 X");
    house.put("gcodes/doomed.gcode", "G28");
    house.put("gcodes/deep/there.gcode", "G28");

    let mut watch = Watch::over(house);

    watch.house.put("gcodes/new.gcode", "G28 Y");
    watch.house.put("gcodes/edited.gcode", "G28 Z");
    watch.house.put("gcodes/deep/there.gcode", "G28 Z");
    fs::rename(
        watch.house.at("gcodes/old name.gcode"),
        watch.house.at("config/new name.gcode"),
    )
    .unwrap();
    fs::remove_file(watch.house.at("gcodes/doomed.gcode")).unwrap();

    let changes = watch.everything_noticed();

    assert_eq!(
        sorted(changes),
        sorted(vec![
            moved(
                Action::MoveFile,
                "gcodes/old name.gcode",
                "config/new name.gcode"
            ),
            alone(Action::ModifyFile, "gcodes/deep/there.gcode"),
            alone(Action::DeleteFile, "gcodes/doomed.gcode"),
            alone(Action::ModifyFile, "gcodes/edited.gcode"),
            alone(Action::CreateFile, "gcodes/new.gcode"),
        ])
    );
}

#[test]
fn an_editor_that_saves_through_other_files_only_modified_one() {
    let house = House::build();

    house.put("config/printer.cfg", "[mcu]");

    let mut watch = Watch::within(
        house,
        WatchLimits {
            quiet: WatchLimits::USUAL_QUIET,
            ..LIMITS
        },
    );

    let at = |name: &str| watch.house.at(&format!("config/{name}"));

    fs::rename(at("printer.cfg"), at("printer.cfg~")).unwrap();
    fs::write(at("printer.cfg"), "[mcu]\nserial: x").unwrap();
    fs::remove_file(at("printer.cfg~")).unwrap();

    assert_eq!(
        watch.everything_noticed(),
        [alone(Action::ModifyFile, "config/printer.cfg")]
    );
}

#[test]
fn a_folder_comes_moves_and_goes_as_one_with_everything_in_it() {
    let mut watch = Watch::over(House::build());
    let at = |watch: &Watch, path: &str| watch.house.at(path);

    watch.house.put("outside/parts/a/b.gcode", "G28");
    watch.house.put("outside/parts/c.gcode", "G28");
    fs::rename(at(&watch, "outside/parts"), at(&watch, "gcodes/parts")).unwrap();

    assert_eq!(
        watch.everything_noticed(),
        [alone(Action::CreateFolder, "gcodes/parts")]
    );

    watch.house.put("gcodes/made/deep/d.gcode", "G28");
    watch.house.put("gcodes/parts/a/b.gcode", "G28 X");

    let made = without_slow_creations_below(watch.everything_noticed(), "gcodes/made");

    assert_eq!(
        sorted(made),
        sorted(vec![
            alone(Action::CreateFolder, "gcodes/made"),
            alone(Action::ModifyFile, "gcodes/parts/a/b.gcode"),
        ])
    );

    fs::rename(at(&watch, "gcodes/parts"), at(&watch, "gcodes/made/parts")).unwrap();
    watch.house.put("gcodes/made/parts/a/b.gcode", "G28 Y");

    assert_eq!(
        watch.everything_noticed(),
        [
            moved(Action::MoveFolder, "gcodes/parts", "gcodes/made/parts"),
            alone(Action::ModifyFile, "gcodes/made/parts/a/b.gcode")
        ]
    );

    watch.house.put("gcodes/made/parts/a/new.gcode", "G28");
    fs::rename(at(&watch, "gcodes/made/parts/a"), at(&watch, "outside/a")).unwrap();
    watch.house.put("outside/a/b.gcode", "G28 Z");
    fs::remove_dir_all(at(&watch, "gcodes/made/deep")).unwrap();

    let gone = watch.everything_noticed();
    let gone = without_slow_deletions_below(gone, "gcodes/made/deep");
    let gone = without_early(
        gone,
        &alone(Action::CreateFile, "gcodes/made/parts/a/new.gcode"),
        &alone(Action::DeleteFolder, "gcodes/made/parts/a"),
    );

    assert_eq!(
        sorted(gone),
        sorted(vec![
            alone(Action::DeleteFolder, "gcodes/made/deep"),
            alone(Action::DeleteFolder, "gcodes/made/parts/a"),
        ])
    );
}

#[test]
fn a_file_put_into_a_folder_made_for_it_is_told_after_the_folder() {
    let house = House::build();

    house.put("gcodes/a.gcode", "G28");
    house.put("gcodes/b.gcode", "G28 X");

    let mut watch = Watch::over(house);

    let at = |name: &str| watch.house.at(&format!("gcodes/{name}"));

    fs::create_dir(at("z")).unwrap();
    fs::rename(at("a.gcode"), at("z/a.gcode")).unwrap();
    fs::rename(at("b.gcode"), at("a.gcode")).unwrap();

    assert_eq!(
        watch.everything_noticed(),
        [
            alone(Action::CreateFolder, "gcodes/z"),
            moved(Action::MoveFile, "gcodes/a.gcode", "gcodes/z/a.gcode"),
            moved(Action::MoveFile, "gcodes/b.gcode", "gcodes/a.gcode"),
        ]
    );
}

#[test]
fn what_we_do_ourselves_is_not_told_but_what_others_do_right_after_is() {
    let house = House::build();

    house.put("gcodes/a.gcode", "G28");
    house.put("gcodes/tree/deep/b.gcode", "G28");

    let mut watch = Watch::over(house);

    let files = watch.house.files.clone();
    let mut upload = files.receive("gcodes", &address("gcodes/up").path).unwrap();

    upload.write(b"G28").unwrap();
    upload
        .finish(&Destination {
            folder: address("gcodes/up").path,
            ..destination("gcodes/load.gcode")
        })
        .unwrap();
    files.create_folder(&address("gcodes/new")).unwrap();
    files
        .move_item(&address("gcodes/a.gcode"), &address("gcodes/new"))
        .unwrap();
    files
        .copy_item(&address("gcodes/new/a.gcode"), &address("gcodes/a.gcode"))
        .unwrap();
    files
        .copy_item(&address("gcodes/tree"), &address("config/copy"))
        .unwrap();
    files
        .move_item(&address("gcodes/tree"), &address("gcodes/new/tree"))
        .unwrap();
    files
        .archive(&[address("gcodes")], &address("config/all.zip"), true)
        .unwrap();
    files.delete_folder(&address("gcodes/up"), true).unwrap();
    files.delete_file(&address("gcodes/a.gcode")).unwrap();

    assert_eq!(watch.everything_noticed(), []);

    files
        .move_item(&address("gcodes/new/tree"), &address("gcodes/tree"))
        .unwrap();
    watch.house.put("gcodes/tree/deep/b.gcode", "G28 X");
    files.delete_file(&address("config/all.zip")).unwrap();
    watch.house.put("config/all.zip", "others");
    watch.house.put("gcodes/new/tree/again.gcode", "G28");

    let changes = without_slow_creations_below(watch.everything_noticed(), "gcodes/new/tree");

    assert_eq!(
        sorted(changes),
        sorted(vec![
            alone(Action::CreateFile, "config/all.zip"),
            alone(Action::CreateFolder, "gcodes/new/tree"),
            alone(Action::ModifyFile, "gcodes/tree/deep/b.gcode"),
        ])
    );
}

#[test]
fn a_file_still_being_written_is_told_once_it_is_whole() {
    let mut watch = Watch::over(House::build());

    let mut whole = File::create(watch.house.at("gcodes/large.gcode")).unwrap();

    whole.write_all(b"G28\n").unwrap();

    assert_eq!(watch.everything_noticed(), []);

    whole.write_all(b"G1 X1\n").unwrap();
    drop(whole);

    let Noticed::Changed(change) = watch.next() else {
        panic!("a change was expected");
    };

    assert_eq!(change.address, address("gcodes/large.gcode"));
    assert_eq!(change.info.size, 10);
    assert_eq!(watch.everything_noticed(), []);
}

#[test]
fn a_package_still_being_written_is_left_alone_and_unpacking_it_later_is_not_told_twice() {
    let mut watch = Watch::over(House::build());

    let files = watch.house.files.clone();
    let path = address("gcodes/cube.ufp").path;
    let package = as_cura_writes_it(b"");

    let mut whole = File::create(watch.house.at("gcodes/cube.ufp")).unwrap();

    whole.write_all(&package).unwrap();

    assert_eq!(watch.everything_noticed(), []);
    assert!(files.unpack_in_place(&path).unwrap().is_none());

    drop(whole);

    let Noticed::Changed(change) = watch.next() else {
        panic!("a change was expected");
    };

    assert_eq!(change.address, address("gcodes/cube.ufp"));
    assert!(files.unpack_in_place(&path).unwrap().is_some());
    assert_eq!(watch.house.text("gcodes/cube.gcode"), GCODE);
    assert_eq!(watch.everything_noticed(), []);
}

#[test]
fn links_reserved_folders_pictures_and_read_only_roots_are_left_alone() {
    let house = House::build();

    house.put("gcodes/.thumbs/a-32x32.png", "");
    house.put("docs/a.md", "");

    let mut watch = Watch::over(house);

    let at = |path: &str| watch.house.at(path);

    fs::write(at("gcodes/vault/secret"), "").unwrap();
    fs::write(at("gcodes/.thumbs/b-32x32.png"), "").unwrap();
    fs::write(at("docs/b.md"), "").unwrap();
    fs::create_dir(at("config/.git")).unwrap();
    fs::write(at("config/.git/HEAD"), "").unwrap();
    symlink(at("docs"), at("config/manual")).unwrap();
    symlink(at("nowhere"), at("config/broken")).unwrap();

    assert_eq!(
        watch.everything_noticed(),
        [alone(Action::CreateFolder, "config/manual")]
    );
}

#[test]
fn a_folder_klipper_gave_up_is_watched_from_then_on() {
    let house = House::build();

    install(&house, "config/firmware");
    install(&house, "config/firmware/next");
    house.put("gcodes/a.gcode", "G28");

    let klipper_names = |house: &House, folder: &str| {
        house
            .files
            .serve_klipper_where_it_says(&house.at(folder), None)
            .unwrap();
    };

    klipper_names(&house, "config/firmware");

    let mut watch = Watch::over(house);

    watch.house.put("config/firmware/klippy/early.py", "");

    assert_eq!(watch.everything_noticed(), []);

    klipper_names(&watch.house, "config/firmware/next");
    watch
        .house
        .put("config/firmware/klippy/klippy.py", "edited");
    watch.house.put("config/firmware/mine/deep/new.cfg", "");
    watch.house.put("config/firmware/next/klippy/new.py", "");

    let changes = without_slow_creations_below(watch.everything_noticed(), "config/firmware/mine");

    assert_eq!(
        sorted(changes),
        sorted(vec![
            alone(Action::ModifyFile, "config/firmware/klippy/klippy.py"),
            alone(Action::CreateFolder, "config/firmware/mine"),
        ])
    );

    watch
        .house
        .put("config/firmware/mine/deep/new.cfg", "edited");
    fs::remove_file(watch.house.at("config/firmware/klippy/early.py")).unwrap();

    assert_eq!(
        sorted(watch.everything_noticed()),
        sorted(vec![
            alone(Action::DeleteFile, "config/firmware/klippy/early.py"),
            alone(Action::ModifyFile, "config/firmware/mine/deep/new.cfg"),
        ])
    );

    install(&watch.house, "outside/klipper");
    klipper_names(&watch.house, "outside/klipper");
    fs::remove_dir_all(watch.house.at("config/firmware")).unwrap();

    let gone = without_slow_deletions_below(watch.everything_noticed(), "config/firmware");

    assert_eq!(gone, [alone(Action::DeleteFolder, "config/firmware")]);
}

#[test]
fn a_flood_is_survived_by_comparing_everything() {
    let house = House::build();

    house.put("gcodes/renamed.gcode", "G28 X1");
    house.put("gcodes/gone.gcode", "G28");
    house.put("gcodes/kept.gcode", "G28");

    let mut watch = Watch::within(
        house,
        WatchLimits {
            unsettled: 10,
            ..LIMITS
        },
    );

    for number in 0..100 {
        watch.house.put(&format!("gcodes/{number:03}.gcode"), "G28");
    }

    fs::rename(
        watch.house.at("gcodes/renamed.gcode"),
        watch.house.at("gcodes/found.gcode"),
    )
    .unwrap();
    fs::remove_file(watch.house.at("gcodes/gone.gcode")).unwrap();

    let mut changes = watch.everything_noticed();

    changes.sort_by(|one, other| one.1.cmp(&other.1));

    assert_eq!(changes.len(), 102);
    assert_eq!(changes[0], alone(Action::CreateFile, "gcodes/000.gcode"));
    assert_eq!(
        changes[100..],
        [
            moved(
                Action::MoveFile,
                "gcodes/renamed.gcode",
                "gcodes/found.gcode"
            ),
            alone(Action::DeleteFile, "gcodes/gone.gcode"),
        ]
    );
}

#[test]
fn running_out_of_watches_is_said_once_and_the_rest_still_noticed() {
    let house = House::build();

    house.put("gcodes/a/b/c/d.gcode", "G28");
    house.put("config/a/b/c/d.cfg", "");

    let limits = WatchLimits {
        folders: 3,
        ..LIMITS
    };
    let watch = Watch::within(house, limits);

    assert!(matches!(
        watch.next(),
        Noticed::WentBlind(FilesError::OutOfWatches { watched: 3 })
    ));

    watch.house.put("gcodes/new.gcode", "G28");

    assert!(matches!(
        watch.next(),
        Noticed::Changed(change) if change.address == address("gcodes/new.gcode")
    ));
}

#[test]
fn a_root_that_vanishes_is_said_and_survived() {
    let mut watch = Watch::over(House::build());

    fs::remove_dir_all(watch.house.at("gcodes")).unwrap();

    assert!(matches!(
        watch.next(),
        Noticed::WentBlind(FilesError::FolderMissing(_))
    ));
    assert_eq!(watch.everything_noticed(), []);
}
