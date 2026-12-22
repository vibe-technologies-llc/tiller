use std::{
    fs::{self, File},
    os::unix::fs::symlink,
    path::Path,
    sync::{Arc, OnceLock, Weak},
    time::{Duration, SystemTime},
};

use parking_lot::Mutex;
use tiller_files::{
    Access, Action, Files, FilesError, InUse, ItemInfo, Permissions, RelativePath, Root, Usage,
};

use crate::house::{House, address, another_disk, destination};

#[test]
fn a_root_is_listed_whole_and_gcodes_shows_only_gcode() {
    let house = House::build();

    house.put("gcodes/b.gcode", "G28");
    house.put("gcodes/A.GCO", "G28");
    house.put("gcodes/notes.txt", "");
    house.put("gcodes/deep/er/c.g", "G28 X");
    house.put("gcodes/vault/hidden.gcode", "");
    house.put("config/printer.cfg", "[mcu]");
    symlink(house.at("gcodes"), house.at("gcodes/deep/again")).unwrap();

    let paths = |root: &str| {
        house
            .files
            .list_root(root)
            .unwrap()
            .into_iter()
            .map(|file| (file.path.to_string(), file.info.size))
            .collect::<Vec<_>>()
    };

    assert_eq!(
        paths("gcodes"),
        [
            ("A.GCO".to_owned(), 3),
            ("b.gcode".to_owned(), 3),
            ("deep/er/c.g".to_owned(), 5)
        ]
    );
    assert_eq!(paths("config"), [("printer.cfg".to_owned(), 5)]);
}

#[test]
fn a_folder_is_listed_with_sizes_times_and_what_the_disk_holds() {
    let house = House::build();
    let moment = SystemTime::UNIX_EPOCH + Duration::from_millis(1_615_077_020_250);

    house.put("config/printer.cfg", "[mcu]");
    fs::create_dir(house.at("config/macros")).unwrap();
    symlink("nowhere", house.at("config/broken")).unwrap();
    symlink(house.at("outside/secret"), house.at("config/client.cfg")).unwrap();
    File::options()
        .write(true)
        .open(house.at("config/printer.cfg"))
        .unwrap()
        .set_modified(moment)
        .unwrap();

    let listing = house.files.list_folder(&address("config")).unwrap();

    assert_eq!(listing.folders.len(), 1);
    assert_eq!(listing.folders[0].name, "macros");
    assert_eq!(listing.files.len(), 2);
    assert_eq!(listing.files[0].name, "client.cfg");
    assert_eq!(listing.files[0].info.permissions, Permissions::Nothing);
    assert_eq!(
        listing.files[1].info,
        ItemInfo {
            modified: 1_615_077_020.25,
            size: 5,
            permissions: Permissions::ReadWrite,
        }
    );
    assert!(listing.disk.total >= listing.disk.used);
    assert!(listing.disk.free > 0);
}

#[test]
fn ten_thousand_files_are_listed_within_a_second() {
    let house = House::build();

    for number in 0..10_000 {
        fs::write(house.at(&format!("gcodes/{number}.gcode")), "").unwrap();
    }

    let started = std::time::Instant::now();
    let listed = house.files.list_root("gcodes").unwrap();

    assert_eq!(listed.len(), 10_000);
    assert!(started.elapsed() < Duration::from_secs(1));
}

#[test]
fn a_folder_is_created_once_and_needs_its_parent() {
    let house = House::build();

    let created = house.files.create_folder(&address("gcodes/new")).unwrap();
    let again = house.files.create_folder(&address("gcodes/new"));
    let orphan = house.files.create_folder(&address("gcodes/no/new"));
    let read_only = house.files.create_folder(&address("logs/new"));

    assert_eq!(created.action, Action::CreateFolder);
    assert_eq!(created.info.permissions, Permissions::ReadWrite);
    assert!(house.at("gcodes/new").is_dir());
    assert!(matches!(again, Err(FilesError::AlreadyExists(_))));
    assert!(matches!(orphan, Err(FilesError::FolderMissing(_))));
    assert!(matches!(read_only, Err(FilesError::FolderReadOnly)));
}

#[test]
fn a_folder_with_something_in_it_goes_only_when_told_to() {
    let house = House::build();
    let parts = address("gcodes/parts");

    house.put("gcodes/parts/sub/a.gcode", "G28");
    symlink(house.at("outside"), house.at("gcodes/parts/usb")).unwrap();

    assert!(matches!(
        house.files.delete_folder(&parts, false),
        Err(FilesError::NotEmpty(_))
    ));

    let deleted = house.files.delete_folder(&parts, true).unwrap();

    assert_eq!(deleted.action, Action::DeleteFolder);
    assert_eq!(deleted.info, ItemInfo::default());
    assert_eq!(house.everything_in("gcodes"), ["vault"]);
    assert_eq!(house.everything_in("outside"), ["secret"]);
    assert!(matches!(
        house.files.delete_folder(&address("gcodes"), true),
        Err(FilesError::RootItself(_))
    ));
    assert!(matches!(
        house.files.delete_folder(&parts, true),
        Err(FilesError::FolderMissing(_))
    ));
}

#[test]
fn deleting_takes_files_and_links_but_no_folders() {
    let house = House::build();

    house.put("config/a.cfg", "");
    fs::create_dir(house.at("config/macros")).unwrap();
    symlink(house.at("outside/secret"), house.at("config/link.cfg")).unwrap();

    house.files.delete_file(&address("config/a.cfg")).unwrap();

    assert!(matches!(
        house.files.delete_file(&address("config/macros")),
        Err(FilesError::NotAFile(_))
    ));
    assert!(matches!(
        house.files.delete_file(&address("logs/klippy.log")),
        Err(FilesError::NotDeletable(_))
    ));

    house
        .files
        .delete_file(&address("config/link.cfg"))
        .unwrap();

    assert_eq!(house.everything_in("config"), ["macros"]);
    assert_eq!(house.text("outside/secret"), "secret");
}

#[test]
fn a_move_renames_replaces_or_goes_into_a_folder() {
    let house = House::build();

    house.put("gcodes/a.gcode", "a");
    house.put("gcodes/b.gcode", "b");
    fs::create_dir(house.at("gcodes/parts")).unwrap();

    let into = house
        .files
        .move_item(&address("gcodes/a.gcode"), &address("gcodes/parts"))
        .unwrap();
    let over = house
        .files
        .move_item(&address("gcodes/parts/a.gcode"), &address("gcodes/b.gcode"))
        .unwrap();
    let folder = house
        .files
        .move_item(&address("gcodes/parts"), &address("config/parts"))
        .unwrap();

    assert_eq!(into.address, address("gcodes/parts/a.gcode"));
    assert_eq!(into.source, Some(address("gcodes/a.gcode")));
    assert_eq!(over.action, Action::MoveFile);
    assert_eq!(folder.action, Action::MoveFolder);
    assert_eq!(house.text("gcodes/b.gcode"), "a");
    assert_eq!(house.everything_in("gcodes"), ["b.gcode", "vault"]);
    assert!(house.at("config/parts").is_dir());
}

#[test]
fn a_move_that_makes_no_sense_is_refused_and_changes_nothing() {
    let house = House::build();

    house.put("gcodes/parts/a.gcode", "a");
    house.put("gcodes/other/parts/b.gcode", "b");

    let attempt = |source: &str, to: &str| {
        house
            .files
            .move_item(&address(source), &address(to))
            .unwrap_err()
    };

    assert!(matches!(
        attempt("gcodes/parts", "gcodes/parts/inner"),
        FilesError::IntoItself(_)
    ));
    assert!(matches!(
        attempt("gcodes/parts", "gcodes/other"),
        FilesError::AlreadyExists(_)
    ));
    assert!(matches!(
        attempt("gcodes/parts", "gcodes/no/parts"),
        FilesError::FolderMissing(_)
    ));
    assert!(matches!(
        attempt("gcodes/none", "gcodes/some"),
        FilesError::Missing(_)
    ));
    assert!(matches!(
        attempt("gcodes/parts", "logs/parts"),
        FilesError::DestinationReadOnly(_)
    ));
    assert!(matches!(
        attempt("gcodes", "config/gcodes"),
        FilesError::RootItself(_)
    ));
    assert!(matches!(
        attempt("gcodes/vault", "config/vault"),
        FilesError::Reserved { .. }
    ));
    assert_eq!(house.everything_in("gcodes"), ["other", "parts", "vault"]);
}

#[test]
fn a_move_to_another_disk_carries_everything_over() {
    let house = House::build();
    let elsewhere = another_disk(house.folder.path());

    let files = Files::open(
        [
            Root::new("gcodes", house.at("gcodes"), Access::ReadWrite),
            Root::new("config", elsewhere.path(), Access::ReadWrite),
        ],
        [],
        house.printing.clone(),
    );

    house.put("gcodes/parts/deep/a.gcode", "a");
    symlink("deep/a.gcode", house.at("gcodes/parts/latest")).unwrap();

    let modified = fs::metadata(house.at("gcodes/parts/deep/a.gcode"))
        .unwrap()
        .modified()
        .unwrap();

    files
        .move_item(&address("gcodes/parts"), &address("config/parts"))
        .unwrap();

    let arrived = elsewhere.path().join("parts/deep/a.gcode");

    assert_eq!(fs::read_to_string(&arrived).unwrap(), "a");
    assert_eq!(
        fs::metadata(&arrived).unwrap().modified().unwrap(),
        modified
    );
    assert_eq!(
        fs::read_link(elsewhere.path().join("parts/latest")).unwrap(),
        Path::new("deep/a.gcode")
    );
    assert_eq!(house.everything_in("gcodes"), ["vault"]);
}

#[test]
fn a_copy_leaves_its_source_and_says_whether_it_replaced_something() {
    let house = House::build();

    house.put("gcodes/parts/a.gcode", "a");
    house.put("config/old.cfg", "old");
    house.put("logs/klippy.log", "log");
    symlink(house.at("outside"), house.at("gcodes/parts/usb")).unwrap();

    let copy = |source: &str, to: &str| house.files.copy_item(&address(source), &address(to));

    let new = copy("gcodes/parts/a.gcode", "gcodes").unwrap();
    let replacing = copy("gcodes/parts/a.gcode", "config/old.cfg").unwrap();
    let from_read_only = copy("logs/klippy.log", "config").unwrap();
    let folder = copy("gcodes/parts", "gcodes/again").unwrap();

    assert_eq!(new.action, Action::CreateFile);
    assert_eq!(new.address, address("gcodes/a.gcode"));
    assert_eq!(new.source, None);
    assert_eq!(replacing.action, Action::ModifyFile);
    assert_eq!(from_read_only.address, address("config/klippy.log"));
    assert_eq!(folder.action, Action::CreateFolder);
    assert_eq!(house.text("config/old.cfg"), "a");
    assert_eq!(house.text("gcodes/again/a.gcode"), "a");
    assert_eq!(house.text("gcodes/parts/a.gcode"), "a");
    assert!(house.at("gcodes/again/usb").is_symlink());
    assert!(matches!(
        copy("gcodes/parts", "gcodes/again"),
        Err(FilesError::AlreadyExists(_))
    ));
    assert!(matches!(
        copy("gcodes/parts", "gcodes/parts/inner"),
        Err(FilesError::IntoItself(_))
    ));
    assert!(matches!(
        copy("gcodes/a.gcode", "gcodes/a.gcode"),
        Err(FilesError::AlreadyExists(_))
    ));
    assert!(matches!(
        copy("gcodes", "config/everything"),
        Err(FilesError::Reserved { .. })
    ));
    assert_eq!(
        house.everything_in("gcodes"),
        ["a.gcode", "again", "parts", "vault"]
    );
}

#[test]
fn the_file_being_printed_and_the_folders_above_it_stay_where_they_are() {
    let house = House::build();
    let printed = "gcodes/job/a.gcode";

    house.put(printed, "a");
    house.put("gcodes/b.gcode", "b");
    symlink(house.at("gcodes/job"), house.at("gcodes/alias")).unwrap();
    house.printing.of(&address(printed));

    let mut upload = house
        .files
        .receive("gcodes", &RelativePath::default())
        .unwrap();

    upload.write(b"new").unwrap();

    let refusals = [
        house.files.delete_file(&address(printed)).map(drop),
        house
            .files
            .delete_file(&address("gcodes/alias/a.gcode"))
            .map(drop),
        house
            .files
            .delete_folder(&address("gcodes/job"), true)
            .map(drop),
        house
            .files
            .move_item(&address("gcodes/job"), &address("gcodes/gone"))
            .map(drop),
        house
            .files
            .move_item(&address("gcodes/b.gcode"), &address(printed))
            .map(drop),
        house
            .files
            .copy_item(&address("gcodes/b.gcode"), &address(printed))
            .map(drop),
        house
            .files
            .archive(&[address("gcodes/b.gcode")], &address(printed), true)
            .map(drop),
    ];

    for (number, refusal) in refusals.into_iter().enumerate() {
        assert!(matches!(refusal, Err(FilesError::InUse)), "{number}");
    }

    assert!(matches!(
        house
            .files
            .refuse_upload_over_what_is_in_use(&destination(printed)),
        Err(FilesError::Loaded)
    ));
    assert!(matches!(
        upload.finish(&destination(printed)),
        Err(FilesError::Loaded)
    ));

    house
        .files
        .copy_item(&address(printed), &address("gcodes/copy.gcode"))
        .unwrap();
    house.files.delete_file(&address("gcodes/b.gcode")).unwrap();

    assert_eq!(house.text(printed), "a");
    assert_eq!(house.everything_in("gcodes/job"), ["a.gcode"]);

    house.printing.set(InUse::Nothing);
    house.files.delete_file(&address(printed)).unwrap();
}

#[test]
fn a_file_printed_through_a_link_is_kept_where_it_really_is() {
    let house = House::build();

    house.put("config/parts/a.gcode", "a");
    house.put("config/parts/b.gcode", "b");
    symlink(house.at("config/parts"), house.at("gcodes/parts")).unwrap();
    house.printing.of(&address("gcodes/parts/a.gcode"));

    for kept in ["config/parts/a.gcode", "gcodes/parts/a.gcode"] {
        assert!(matches!(
            house.files.delete_file(&address(kept)),
            Err(FilesError::InUse)
        ));
    }

    assert!(matches!(
        house
            .files
            .move_item(&address("config/parts"), &address("config/gone")),
        Err(FilesError::InUse)
    ));

    house
        .files
        .delete_file(&address("config/parts/b.gcode"))
        .unwrap();

    assert_eq!(house.everything_in("config/parts"), ["a.gcode"]);
}

#[test]
fn a_file_asked_for_in_other_letters_is_the_one_klipper_would_open() {
    let house = House::build();

    house.put("gcodes/parts/Benchy.gcode", "a");
    house.printing.of(&address("gcodes/PARTS/benchy.gcode"));

    assert!(matches!(
        house
            .files
            .delete_file(&address("gcodes/parts/Benchy.gcode")),
        Err(FilesError::InUse)
    ));
    assert!(matches!(
        house.files.delete_folder(&address("gcodes/parts"), true),
        Err(FilesError::InUse)
    ));
}

#[test]
fn while_nobody_knows_which_file_is_printed_none_of_the_root_is_touched() {
    let house = House::build();

    house.put("gcodes/parts/a.gcode", "a");
    house.put("config/printer.cfg", "[mcu]");
    symlink(house.at("gcodes/parts"), house.at("config/parts")).unwrap();
    house.printing.set(InUse::AnythingIn {
        root: "gcodes".to_owned(),
    });

    for held in ["gcodes/parts/a.gcode", "config/parts/a.gcode"] {
        assert!(matches!(
            house.files.delete_file(&address(held)),
            Err(FilesError::InUse)
        ));
        assert!(matches!(
            house
                .files
                .copy_item(&address("config/printer.cfg"), &address(held)),
            Err(FilesError::InUse)
        ));
    }

    let copy = |destination| {
        house
            .files
            .copy_item(&address("config/printer.cfg"), &address(destination))
    };

    copy("config/copy.cfg").unwrap();
    copy("gcodes/new.gcode").unwrap();
    house
        .files
        .delete_file(&address("config/printer.cfg"))
        .unwrap();

    assert_eq!(house.text("gcodes/parts/a.gcode"), "a");
}

#[derive(Debug, Default)]
struct StartingMidway {
    files: OnceLock<Weak<Files>>,
    refusals: Mutex<Vec<bool>>,
}

impl Usage for StartingMidway {
    fn in_use(&self) -> InUse {
        let files = self.files.get().unwrap().upgrade().unwrap();
        let is_refused = |path| {
            matches!(
                files.refuse_if_in_hand(&address(path)),
                Err(FilesError::InUse)
            )
        };

        self.refusals.lock().extend([
            is_refused("gcodes/job/a.gcode"),
            is_refused("gcodes/alias/a.gcode"),
            is_refused("gcodes/b.gcode"),
        ]);

        InUse::Nothing
    }
}

#[test]
fn a_file_is_in_hand_from_before_the_question_until_the_change_is_done() {
    let house = House::build();
    let starting = Arc::new(StartingMidway::default());

    let files = Arc::new(Files::open(
        [Root::new("gcodes", house.at("gcodes"), Access::ReadWrite)],
        [],
        starting.clone(),
    ));

    starting.files.set(Arc::downgrade(&files)).unwrap();
    house.put("gcodes/job/a.gcode", "a");
    house.put("gcodes/b.gcode", "b");
    symlink(house.at("gcodes/job"), house.at("gcodes/alias")).unwrap();

    files
        .move_item(&address("gcodes/job"), &address("gcodes/moved"))
        .unwrap();

    assert_eq!(*starting.refusals.lock(), [true, true, false]);

    files
        .refuse_if_in_hand(&address("gcodes/moved/a.gcode"))
        .unwrap();
}
