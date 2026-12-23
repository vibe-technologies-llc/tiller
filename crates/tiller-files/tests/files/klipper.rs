use std::{
    fs,
    os::unix::fs::{MetadataExt as _, symlink},
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    thread,
};

use tiller_files::{Access, FilesError, KlippersLog, Root};

use crate::house::{House, address};

pub fn install(house: &House, folder: &str) {
    for path in ["klippy/klippy.py", "docs/Features.md", "config/example.cfg"] {
        house.put(&format!("{folder}/{path}"), folder);
    }
}

fn read(house: &House, path: &str) -> Result<Vec<u8>, FilesError> {
    let file = house.files.open_file(&address(path))?;

    Ok(file
        .read_at(0, usize::try_from(file.size()).unwrap())
        .unwrap())
}

fn is_too_much(house: &House, folder: &Path, home: Option<&Path>) -> bool {
    matches!(
        house.files.serve_klipper_where_it_says(folder, home),
        Err(FilesError::MoreThanKlipper(_))
    )
}

fn log_at(house: &House, path: &str) -> KlippersLog {
    KlippersLog {
        path: house.at(path),
        written_by: fs::metadata(house.folder.path()).unwrap().uid(),
    }
}

#[test]
fn klipper_names_its_folder_and_only_what_is_public_in_it_is_served() {
    let house = House::build();

    install(&house, "config/firmware");

    let named = house.at("config/firmware");
    let appeared = house
        .files
        .serve_klipper_where_it_says(&named, None)
        .unwrap();
    let again = house
        .files
        .serve_klipper_where_it_says(&named, None)
        .unwrap();

    assert_eq!(
        appeared.iter().map(Root::name).collect::<Vec<_>>(),
        ["config_examples", "docs"]
    );
    assert!(
        appeared
            .iter()
            .all(|root| root.access() == Access::ReadOnly)
    );
    assert_eq!(again, []);
    assert!(read(&house, "config_examples/example.cfg").is_ok());
    assert!(matches!(
        read(&house, "config/firmware/klippy/klippy.py"),
        Err(FilesError::Reserved { reserved, .. }) if reserved == "klipper"
    ));
    assert!(matches!(
        house.files.delete_folder(&address("config/firmware"), true),
        Err(FilesError::Reserved { .. })
    ));
}

#[test]
fn a_named_folder_never_opens_more_than_klipper() {
    let house = House::build();

    for folder in [
        ".",
        "config",
        "gcodes/vault",
        "gcodes/vault/deep",
        "home/pi",
    ] {
        install(&house, folder);
    }

    house.put("outside/.ssh/id", "key");
    install(&house, "linked");
    fs::remove_dir_all(house.at("linked/config")).unwrap();
    symlink(house.at("outside"), house.at("linked/config")).unwrap();
    symlink(house.folder.path(), house.at("outside/everything")).unwrap();

    let home = house.at("home/pi");
    let before = house.files.roots();

    for folder in [
        ".",
        "config",
        "gcodes/vault",
        "gcodes/vault/deep",
        "home/pi",
        "outside/everything",
    ] {
        assert!(
            is_too_much(&house, &house.at(folder), Some(&home)),
            "{folder}"
        );
    }

    for folder in [
        Path::new("/"),
        Path::new(""),
        Path::new("klipper"),
        &house.at("outside"),
        &house.at("missing"),
    ] {
        assert!(
            matches!(
                house.files.serve_klipper_where_it_says(folder, Some(&home)),
                Err(FilesError::NotKlipper(_))
            ),
            "{}",
            folder.display()
        );
    }

    assert_eq!(house.files.roots(), before);

    house
        .files
        .serve_klipper_where_it_says(&house.at("linked"), Some(&home))
        .unwrap();

    assert!(matches!(
        read(&house, "config_examples/.ssh/id"),
        Err(FilesError::UnknownRoot(_))
    ));
}

#[test]
fn a_folder_of_klippers_swapped_for_a_link_lets_nothing_out() {
    let house = House::build();

    install(&house, "firmware");
    house
        .files
        .serve_klipper_where_it_says(&house.at("firmware"), None)
        .unwrap();

    fs::remove_dir_all(house.at("firmware/config")).unwrap();
    symlink(house.at("outside"), house.at("firmware/config")).unwrap();

    assert!(matches!(
        read(&house, "config_examples/secret"),
        Err(FilesError::LeadsOut(_))
    ));
}

#[test]
fn the_source_stays_reserved_while_klippers_folders_change_under_a_call() {
    let house = House::build();
    let stop = AtomicBool::new(false);

    install(&house, "config/firmware");
    install(&house, "config/firmware/older");

    let folders = ["config/firmware", "config/firmware/older"].map(|folder| house.at(folder));
    let name = |folder: &Path| {
        house
            .files
            .serve_klipper_where_it_says(folder, None)
            .unwrap();
    };

    name(&folders[0]);

    thread::scope(|scope| {
        scope.spawn(|| {
            while !stop.load(Ordering::Relaxed) {
                folders.iter().rev().for_each(|folder| name(folder));
            }
        });

        for _ in 0..5_000 {
            let source = read(&house, "config/firmware/older/klippy/klippy.py");
            let example = read(&house, "config_examples/example.cfg");

            assert!(matches!(source, Err(FilesError::Reserved { .. })));
            assert!(
                matches!(
                    &example,
                    Ok(text) if text == b"config/firmware" || text == b"config/firmware/older"
                ) || matches!(
                    example,
                    Err(FilesError::Reserved { .. } | FilesError::LeadsOut(_))
                )
            );
        }

        stop.store(true, Ordering::Relaxed);
    });
}

#[test]
fn only_a_log_klipper_could_have_written_is_opened() {
    let house = House::build();

    house.put("elsewhere/voron.log", "Start printer");
    house.put("elsewhere/id_rsa", "key");
    house.put("gcodes/vault/a.log", "vault");
    fs::create_dir(house.at("elsewhere/folder.log")).unwrap();
    symlink(
        house.at("elsewhere/id_rsa"),
        house.at("elsewhere/linked.log"),
    )
    .unwrap();

    let log = log_at(&house, "elsewhere/voron.log");
    let opened = house.files.open_klippers_log(&log).unwrap();

    assert_eq!(opened.name(), "voron.log");
    assert_eq!(opened.read_at(0, 13).unwrap(), b"Start printer");

    let of_somebody_else = KlippersLog {
        written_by: log.written_by + 1,
        ..log
    };
    let relative = KlippersLog {
        path: "voron.log".into(),
        ..log_at(&house, "")
    };

    for refused in [
        of_somebody_else,
        relative,
        log_at(&house, "elsewhere/id_rsa"),
        log_at(&house, "elsewhere/linked.log"),
        log_at(&house, "elsewhere/folder.log"),
        log_at(&house, "gcodes/vault/a.log"),
    ] {
        assert!(
            matches!(
                house.files.open_klippers_log(&refused),
                Err(FilesError::NotKlippersLog(_))
            ),
            "{refused:?}"
        );
    }
}

#[test]
fn a_log_is_rolled_over_beside_itself_and_never_onto_another_file() {
    let house = House::build();

    house.put("elsewhere/voron.log", "first");
    house.put("elsewhere/voron.log.kept", "kept");

    let log = log_at(&house, "elsewhere/voron.log");
    let found = house.files.find_klippers_log_to_roll(&log).unwrap();

    assert!(matches!(
        found.roll_over("kept"),
        Err(FilesError::AlreadyExists(name)) if name == "voron.log.kept"
    ));
    assert_eq!(house.text("elsewhere/voron.log"), "first");
    assert_eq!(house.text("elsewhere/voron.log.kept"), "kept");

    found.roll_over("now").unwrap();

    assert_eq!(house.text("elsewhere/voron.log.now"), "first");
    assert!(!house.at("elsewhere/voron.log").exists());
    assert!(matches!(
        found.roll_over("later"),
        Err(FilesError::NoKlippersLog(_))
    ));
    assert!(matches!(
        house.files.find_klippers_log_to_roll(&log),
        Err(FilesError::NoKlippersLog(_))
    ));
}

#[test]
fn a_linked_log_is_rolled_over_where_it_really_lies() {
    let house = House::build();

    house.put("elsewhere/real.log", "real");
    symlink(house.at("elsewhere/real.log"), house.at("linked.log")).unwrap();

    let log = log_at(&house, "linked.log");

    house
        .files
        .find_klippers_log_to_roll(&log)
        .unwrap()
        .roll_over("now")
        .unwrap();

    assert_eq!(house.text("elsewhere/real.log.now"), "real");
    assert!(house.at("linked.log").is_symlink());
}

#[test]
fn what_took_the_place_of_a_log_is_not_renamed() {
    let house = House::build();

    house.put("elsewhere/voron.log", "first");
    house.put("elsewhere/id_rsa", "key");

    let log = log_at(&house, "elsewhere/voron.log");
    let found = house.files.find_klippers_log_to_roll(&log).unwrap();

    fs::remove_file(house.at("elsewhere/voron.log")).unwrap();
    symlink(
        house.at("elsewhere/id_rsa"),
        house.at("elsewhere/voron.log"),
    )
    .unwrap();

    assert!(matches!(
        found.roll_over("now"),
        Err(FilesError::NotKlippersLog(_))
    ));
    assert!(house.at("elsewhere/voron.log").is_symlink());
}
