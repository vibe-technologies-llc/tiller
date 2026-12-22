use std::{
    collections::BTreeMap, fs, io::Read as _, os::unix::fs::symlink, sync::Arc, time::SystemTime,
};

use tiller_files::{
    Access, Action, Destination, Files, FilesError, RelativePath, Root, Upload,
    default_archive_name,
};
use zip::ZipArchive;

use crate::house::{House, address, another_disk, destination};

const SHA256_OF_G28: &str = "f3bfcb90d1ca0282a1cb6d92840f62cf518698cac0fa47cce82950da1b566b3a";

fn upload_of(house: &House, text: &str) -> Upload {
    let mut upload = house
        .files
        .receive("gcodes", &RelativePath::default())
        .unwrap();

    upload.write(text.as_bytes()).unwrap();

    upload
}

#[test]
fn an_upload_is_whole_or_absent() {
    let house = House::build();

    house.put("gcodes/a.gcode", "old");

    let upload = upload_of(&house, "G28");

    assert_eq!(house.text("gcodes/a.gcode"), "old");
    assert_eq!(house.files.list_root("gcodes").unwrap().len(), 1);

    let received = upload.finish(&destination("gcodes/a.gcode")).unwrap();

    assert_eq!(received.file.action, Action::CreateFile);
    assert_eq!(received.file.info.size, 3);
    assert_eq!(house.text("gcodes/a.gcode"), "G28");

    drop(upload_of(&house, "cut off"));

    assert_eq!(house.everything_in("gcodes"), ["a.gcode", "vault"]);
}

#[test]
fn a_checksum_is_compared_in_either_case_and_a_wrong_one_leaves_nothing() {
    let house = House::build();
    let calculated = match upload_of(&house, "G28").finish(&Destination {
        checksum: Some("00".to_owned()),
        ..destination("gcodes/deep/a.gcode")
    }) {
        Err(FilesError::ChecksumMismatch { calculated, .. }) => calculated,
        other => panic!("{other:?}"),
    };

    assert_eq!(house.everything_in("gcodes"), ["vault"]);

    upload_of(&house, "G28")
        .finish(&Destination {
            checksum: Some(calculated.to_uppercase()),
            ..destination("gcodes/a.gcode")
        })
        .unwrap();

    assert_eq!(calculated, SHA256_OF_G28);
    assert_eq!(house.text("gcodes/a.gcode"), "G28");
}

#[test]
fn the_folders_of_the_path_are_made_and_unmade_if_the_file_cannot_follow() {
    let house = House::build();
    let below = |folder: &str, name: &str| Destination {
        folder: RelativePath::parse(folder).unwrap(),
        name: RelativePath::parse(name).unwrap(),
        ..destination("gcodes")
    };

    let received = upload_of(&house, "G28")
        .finish(&below("a/b", "c.gcode"))
        .unwrap();
    let made = received
        .folders
        .iter()
        .map(|change| change.address.to_string())
        .collect::<Vec<_>>();

    assert_eq!(made, ["gcodes/a", "gcodes/a/b"]);
    assert_eq!(received.file.address, address("gcodes/a/b/c.gcode"));

    assert!(matches!(
        upload_of(&house, "G28").finish(&below("x/y", "missing/c.gcode")),
        Err(FilesError::FolderMissing(_))
    ));
    assert!(matches!(
        upload_of(&house, "G28").finish(&below("a", "b")),
        Err(FilesError::AlreadyExists(_))
    ));
    assert!(matches!(
        upload_of(&house, "G28").finish(&below("a", "")),
        Err(FilesError::UnfitName(_))
    ));
    assert_eq!(house.everything_in("gcodes"), ["a", "vault"]);
}

#[test]
fn an_upload_that_turns_out_to_belong_on_another_disk_arrives_there() {
    let house = House::build();
    let elsewhere = another_disk(house.folder.path());

    let files = Arc::new(Files::open(
        [
            Root::new("gcodes", house.at("gcodes"), Access::ReadWrite),
            Root::new("config", elsewhere.path(), Access::ReadWrite),
        ],
        [],
        house.printing.clone(),
    ));

    let mut upload = files.receive("gcodes", &RelativePath::default()).unwrap();

    upload.write(b"[mcu]").unwrap();
    upload.finish(&destination("config/printer.cfg")).unwrap();

    let there = fs::read_dir(elsewhere.path()).unwrap().count();

    assert_eq!(
        fs::read_to_string(elsewhere.path().join("printer.cfg")).unwrap(),
        "[mcu]"
    );
    assert_eq!(there, 1);
    assert_eq!(house.everything_in("gcodes"), ["vault"]);
}

#[test]
fn a_disk_without_room_to_spare_takes_nothing() {
    let house = House::build();

    house.put("gcodes/a.gcode", "a");

    let full = Files::open(
        [Root::new("gcodes", house.at("gcodes"), Access::ReadWrite)],
        [],
        house.printing.clone(),
    )
    .leaving_free(u64::MAX);
    let full = Arc::new(full);

    let mut upload = full.receive("gcodes", &RelativePath::default()).unwrap();

    assert!(matches!(upload.write(b"G28"), Err(FilesError::NoRoom)));
    assert!(matches!(
        full.copy_item(&address("gcodes/a.gcode"), &address("gcodes/b.gcode")),
        Err(FilesError::NoRoom)
    ));

    drop(upload);

    assert_eq!(house.everything_in("gcodes"), ["a.gcode", "vault"]);
}

#[test]
fn what_a_crash_left_is_swept_and_what_is_under_way_is_not() {
    let house = House::build();
    let crashed = House::within(house.folder.path());

    let abandoned = Arc::new(Files::open(
        [Root::new("gcodes", house.at("gcodes"), Access::ReadWrite)],
        [],
        house.printing.clone(),
    ));

    fs::create_dir(house.at("gcodes/deep")).unwrap();
    std::mem::forget(
        abandoned
            .receive("gcodes", &RelativePath::parse("deep").unwrap())
            .unwrap(),
    );
    house.put("gcodes/.tiller-0-1.part/half/a.gcode", "a");
    house.put("gcodes/.tiller.gcode", "mine");
    symlink(crashed.folder.path(), house.at("gcodes/link")).unwrap();
    crashed.put("gcodes/.tiller-0-2.part", "not ours to touch");

    let under_way = upload_of(&house, "G28");

    assert_eq!(house.files.sweep().unwrap(), 2);

    under_way.finish(&destination("gcodes/a.gcode")).unwrap();

    assert_eq!(
        house.everything_in("gcodes"),
        [".tiller.gcode", "a.gcode", "deep", "link", "vault"]
    );
    assert_eq!(house.everything_in("gcodes/deep"), Vec::<String>::new());
    assert_eq!(
        crashed.everything_in("gcodes"),
        [".tiller-0-2.part", "vault"]
    );
}

#[test]
fn an_archive_holds_files_and_whole_folders_but_nothing_from_outside() {
    let house = House::build();

    house.put("config/printer.cfg", "[mcu]");
    house.put("config/macros/deep/a.cfg", "[gcode_macro A]");
    house.put("logs/klippy.log", "log");
    house.put("gcodes/vault/key", "key");
    symlink(house.at("outside/secret"), house.at("config/client.cfg")).unwrap();
    symlink(house.at("outside"), house.at("config/usb")).unwrap();

    let items = ["config/printer.cfg", "config", "logs", "gcodes"].map(address);

    for store_only in [false, true] {
        let packed = house
            .files
            .archive(&items, &address("config/all.zip"), store_only)
            .unwrap();

        let mut archive =
            ZipArchive::new(fs::File::open(house.at("config/all.zip")).unwrap()).unwrap();
        let mut held = BTreeMap::new();

        for index in 0..archive.len() {
            let mut entry = archive.by_index(index).unwrap();
            let mut text = String::new();

            entry.read_to_string(&mut text).unwrap();
            held.insert(entry.name().unwrap().to_string(), text);
        }

        assert_eq!(packed.action, Action::CreateFile);
        assert_eq!(
            held,
            BTreeMap::from(
                [
                    ("config/macros/deep/a.cfg", "[gcode_macro A]"),
                    ("config/printer.cfg", "[mcu]"),
                    ("logs/klippy.log", "log"),
                ]
                .map(|(name, text)| (name.to_owned(), text.to_owned()))
            )
        );
    }
}

#[test]
fn an_archive_that_cannot_be_finished_leaves_the_old_one() {
    let house = House::build();
    let old = address("config/all.zip");

    house.put("config/all.zip", "old");
    house.put("config/a.cfg", "a");

    let pack = |items: &[&str], to: &str| {
        let items = items.iter().map(|item| address(item)).collect::<Vec<_>>();

        house
            .files
            .archive(&items, &address(to), false)
            .unwrap_err()
    };

    assert!(matches!(
        house.files.archive(&[], &old, false),
        Err(FilesError::NothingToArchive)
    ));
    assert!(matches!(
        pack(&["config/a.cfg", "config/none"], "config/all.zip"),
        FilesError::Missing(_)
    ));
    assert!(matches!(
        pack(&["config/a.cfg"], "config"),
        FilesError::RootItself(_)
    ));
    assert!(matches!(
        pack(&["config/a.cfg"], "logs/all.zip"),
        FilesError::DestinationReadOnly(_)
    ));
    assert_eq!(house.text("config/all.zip"), "old");
    assert_eq!(house.everything_in("config"), ["a.cfg", "all.zip"]);
}

#[test]
fn an_archive_without_a_name_is_called_after_the_moment() {
    let name = default_archive_name(SystemTime::UNIX_EPOCH);

    assert!(name.starts_with("collection-19"), "{name}");
    assert_eq!(name.len(), "collection-19700101-000000.zip".len());
}
