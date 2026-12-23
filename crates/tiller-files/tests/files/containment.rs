use std::{
    collections::HashSet,
    fs,
    os::unix::fs::symlink,
    sync::atomic::{AtomicBool, Ordering},
    thread,
};

use tiller_files::{Address, FilesError, Permissions, RelativePath};

use crate::house::{House, address, destination};

type Attempt = fn(&House, &Address) -> Result<(), FilesError>;

const ATTEMPTS: [(&str, Attempt); 8] = [
    ("read", |house, at| house.files.open_file(at).map(drop)),
    ("list", |house, at| house.files.list_folder(at).map(drop)),
    ("create", |house, at| {
        house.files.create_folder(at).map(drop)
    }),
    ("delete", |house, at| house.files.delete_file(at).map(drop)),
    ("clear", |house, at| {
        house.files.delete_folder(at, true).map(drop)
    }),
    ("copy", |house, at| {
        house.files.copy_item(at, &address("config/copy")).map(drop)
    }),
    ("overwrite", |house, at| {
        house.files.copy_item(&address("config/own"), at).map(drop)
    }),
    ("pack", |house, at| {
        house
            .files
            .archive(std::slice::from_ref(at), &address("config/a.zip"), false)
            .map(drop)
    }),
];

#[test]
fn a_link_out_of_the_roots_is_refused_by_its_name() {
    let house = House::build();

    house.put("config/own", "own");
    symlink(house.at("outside"), house.at("gcodes/usb")).unwrap();
    symlink(house.at("outside/secret"), house.at("gcodes/leak")).unwrap();

    for (path, link) in [
        ("gcodes/usb/secret", "gcodes/usb"),
        ("gcodes/usb/new", "gcodes/usb"),
    ] {
        for (what, attempt) in ATTEMPTS {
            assert!(
                matches!(attempt(&house, &address(path)), Err(FilesError::LeadsOut(named)) if named == link),
                "{what} {path}"
            );
        }
    }

    assert!(matches!(
        house.files.open_file(&address("gcodes/leak")),
        Err(FilesError::LeadsOut(named)) if named == "gcodes/leak"
    ));
    assert!(matches!(
        house
            .files
            .copy_item(&address("config/own"), &address("gcodes/leak")),
        Err(FilesError::LeadsOut(_))
    ));
    assert_eq!(house.text("outside/secret"), "secret");
    assert_eq!(house.everything_in("outside"), ["secret"]);
}

#[test]
fn a_link_to_somewhere_inside_a_root_is_followed() {
    let house = House::build();

    house.put("gcodes/real/part.gcode", "G28");
    symlink(house.at("gcodes/real"), house.at("config/parts")).unwrap();
    symlink("real/part.gcode", house.at("gcodes/latest.gcode")).unwrap();

    let through_a_folder = address("config/parts/part.gcode");
    let mut upload = house
        .files
        .receive("gcodes", &RelativePath::default())
        .unwrap();

    assert_eq!(house.files.open_file(&through_a_folder).unwrap().size(), 3);

    upload.write(b"G29").unwrap();
    upload.finish(&destination("gcodes/latest.gcode")).unwrap();

    assert_eq!(house.text("gcodes/real/part.gcode"), "G29");
    assert!(house.at("gcodes/latest.gcode").is_symlink());
}

#[test]
fn a_link_from_a_writable_root_into_a_read_only_one_writes_nothing() {
    let house = House::build();

    house.put("logs/klippy.log", "log");
    symlink(house.at("logs"), house.at("config/logs")).unwrap();

    let log = address("config/logs/klippy.log");
    let listing = house.files.list_folder(&address("config/logs")).unwrap();

    assert_eq!(listing.files[0].info.permissions, Permissions::Read);
    assert!(matches!(
        house.files.delete_file(&log),
        Err(FilesError::NotDeletable(_))
    ));
    assert!(matches!(
        house.files.move_item(&log, &address("config/taken")),
        Err(FilesError::SourceReadOnly(_))
    ));
}

#[test]
fn reserved_folders_and_git_are_neither_served_nor_written() {
    let house = House::build();

    house.put("config/own", "own");
    house.put("gcodes/vault/key", "key");
    house.put("config/.git/config", "[core]");
    symlink(house.at("config/.git"), house.at("config/history")).unwrap();

    for (what, attempt) in ATTEMPTS {
        assert!(
            matches!(
                attempt(&house, &address("config/.git/config")),
                Err(FilesError::Git)
            ),
            "{what}"
        );
        assert!(
            matches!(
                attempt(&house, &address("gcodes/vault/key")),
                Err(FilesError::Reserved { reserved, .. }) if reserved == "vault"
            ),
            "{what}"
        );
    }

    for refused in [
        house.files.open_file(&address("config/history")).map(drop),
        house.files.create_folder(&address("config/.GIT")).map(drop),
        house
            .files
            .move_item(&address("config/own"), &address("config/.git"))
            .map(drop),
    ] {
        assert!(matches!(refused, Err(FilesError::Git)));
    }

    let listing = house.files.list_folder(&address("gcodes")).unwrap();

    assert_eq!(listing.folders[0].name, "vault");
    assert_eq!(listing.folders[0].info.permissions, Permissions::Nothing);
    assert_eq!(house.text("config/.git/config"), "[core]");
    assert_eq!(house.text("gcodes/vault/key"), "key");
}

#[test]
fn a_folder_swapped_for_a_link_during_a_call_never_lets_anything_out() {
    let house = House::build();
    let stop = AtomicBool::new(false);

    house.put("gcodes/a/secret", "public");
    symlink(house.at("outside"), house.at("gcodes/evil")).unwrap();

    let (read, refused) = thread::scope(|scope| {
        scope.spawn(|| {
            let (inside, aside, evil) = (
                house.at("gcodes/a"),
                house.at("gcodes/aside"),
                house.at("gcodes/evil"),
            );

            while !stop.load(Ordering::Relaxed) {
                fs::rename(&inside, &aside).unwrap();
                fs::rename(&evil, &inside).unwrap();
                fs::rename(&inside, &evil).unwrap();
                fs::rename(&aside, &inside).unwrap();
            }
        });

        let mut read = HashSet::new();
        let mut refused = 0;

        for _ in 0..20_000 {
            match house.files.open_file(&address("gcodes/a/secret")) {
                Ok(file) => drop(read.insert(file.read_at(0, 6).ok())),
                Err(_) => refused += 1,
            }

            let _ = house.files.delete_file(&address("gcodes/a/unwanted"));
            let _ = house.files.create_folder(&address("gcodes/a/made"));
        }

        stop.store(true, Ordering::Relaxed);

        (read, refused)
    });

    assert_eq!(read, HashSet::from([Some(b"public".to_vec())]));
    assert!(refused > 0);
    assert_eq!(house.everything_in("outside"), ["secret"]);
}

#[test]
fn a_name_that_would_break_out_of_a_command_is_not_created() {
    let house = House::build();

    house.put("gcodes/a.gcode", "G28");

    for name in ["gcodes/a\nM112", "gcodes/a\r", "gcodes/\u{1b}[2J"] {
        let named = address(name);

        assert!(matches!(
            house.files.create_folder(&named),
            Err(FilesError::UnfitName(_))
        ));
        assert!(matches!(
            house.files.move_item(&address("gcodes/a.gcode"), &named),
            Err(FilesError::UnfitName(_))
        ));
    }

    assert!(matches!(
        house.files.create_folder(&address("gcodes/.tiller-mine")),
        Err(FilesError::UnfitName(_))
    ));
}

#[test]
fn a_root_whose_folder_is_missing_is_left_out_unless_it_can_be_made() {
    let house = House::build();

    let roots = house.files.roots();

    let names = roots
        .iter()
        .map(tiller_files::Root::name)
        .collect::<Vec<_>>();

    assert_eq!(names, ["gcodes", "config", "logs", "docs"]);
    assert!(matches!(
        house.files.list_root("absent"),
        Err(FilesError::UnknownRoot(_))
    ));
}
