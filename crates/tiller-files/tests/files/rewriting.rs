use std::{
    fs::{self, Permissions},
    os::unix::fs::{PermissionsExt as _, symlink},
};

use tiller_files::{Action, FilesError, Rewrite};

use crate::house::{House, address};

const MAIN: &str = "config/printer.cfg";
const COPY: &str = "config/printer-1.cfg";
const NEW: &str = "config/new.cfg";

fn changed(before: &str, after: &str) -> Rewrite {
    Rewrite {
        address: address(MAIN),
        before: Some(before.into()),
        after: after.into(),
        copy: Some(address(COPY)),
    }
}

fn new_file() -> Rewrite {
    Rewrite {
        address: address(NEW),
        before: None,
        after: "new".into(),
        copy: None,
    }
}

#[test]
fn a_file_is_replaced_with_its_permissions_and_a_copy_stays_beside_it() {
    let house = House::build();

    house.put(MAIN, "old");
    fs::set_permissions(house.at(MAIN), Permissions::from_mode(0o640)).unwrap();

    let changes = house
        .files
        .rewrite(vec![new_file(), changed("old", "newer")])
        .unwrap();

    let told = changes
        .iter()
        .map(|change| (change.action, change.address.to_string()))
        .collect::<Vec<_>>();
    let mode = |path: &str| fs::metadata(house.at(path)).unwrap().permissions().mode() & 0o777;

    assert_eq!(
        told,
        [
            (Action::CreateFile, COPY.to_owned()),
            (Action::CreateFile, NEW.to_owned()),
            (Action::ModifyFile, MAIN.to_owned()),
        ]
    );
    assert_eq!(house.text(MAIN), "newer");
    assert_eq!(house.text(COPY), "old");
    assert_eq!([mode(MAIN), mode(COPY)], [0o640; 2]);
}

#[test]
fn nothing_is_written_once_one_file_is_not_what_it_was() {
    let house = House::build();

    house.put(MAIN, "edited");

    let refused = house
        .files
        .rewrite(vec![new_file(), changed("old", "newer")]);

    assert!(matches!(refused, Err(FilesError::ChangedMeanwhile(file)) if file == MAIN));

    house.put(MAIN, "old");
    house.put(NEW, "");

    let refused = house
        .files
        .rewrite(vec![new_file(), changed("old", "newer")]);

    assert!(matches!(refused, Err(FilesError::ChangedMeanwhile(file)) if file == NEW));
    assert_eq!(house.text(MAIN), "old");
    assert_eq!(house.everything_in("config"), ["new.cfg", "printer.cfg"]);
}

#[test]
fn a_full_disk_leaves_everything_as_it_was() {
    let house = House::build();

    house.put(MAIN, "old");
    house.files.leave_free(u64::MAX);

    let refused = house
        .files
        .rewrite(vec![new_file(), changed("old", "newer")]);

    assert!(matches!(refused, Err(FilesError::NoRoom)));
    assert_eq!(house.text(MAIN), "old");
    assert_eq!(house.everything_in("config"), ["printer.cfg"]);
}

#[test]
fn a_copy_never_takes_the_place_of_another_file() {
    let house = House::build();

    house.put(MAIN, "old");
    house.put(COPY, "precious");

    let refused = house.files.rewrite(vec![changed("old", "newer")]);

    assert!(matches!(refused, Err(FilesError::AlreadyExists(file)) if file == COPY));
    assert_eq!(house.text(COPY), "precious");
    assert_eq!(house.text(MAIN), "old");
}

#[test]
fn what_cannot_be_replaced_is_said_beforehand() {
    let house = House::following_links_into(&["outside"]);

    house.put(MAIN, "old");
    house.put("config/closed/a.cfg", "a");
    house.put("config/locked.cfg", "a");
    fs::create_dir(house.at("config/folder")).unwrap();
    symlink(house.at("outside/secret"), house.at("config/linked.cfg")).unwrap();
    symlink(house.at("config/none"), house.at("config/dangling.cfg")).unwrap();
    fs::set_permissions(house.at("config/closed"), Permissions::from_mode(0o555)).unwrap();
    fs::set_permissions(house.at("config/locked.cfg"), Permissions::from_mode(0o444)).unwrap();

    let refusal = |path: &str| house.files.refuse_unless_replaceable(&address(path));

    assert!(refusal(MAIN).is_ok());
    assert!(refusal(NEW).is_ok());
    assert!(matches!(
        refusal("config/linked.cfg"),
        Err(FilesError::DestinationReadOnly(_))
    ));
    assert!(matches!(
        refusal("config/dangling.cfg"),
        Err(FilesError::LeadsNowhere(_))
    ));
    assert!(matches!(
        refusal("config/folder"),
        Err(FilesError::NotAFile(_))
    ));

    for path in [
        "config/closed/a.cfg",
        "config/closed/b.cfg",
        "config/locked.cfg",
    ] {
        assert!(
            matches!(refusal(path), Err(FilesError::NotPermitted(_))),
            "{path}"
        );
    }

    fs::set_permissions(house.at("config/closed"), Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn a_file_is_read_whole_or_not_at_all() {
    let house = House::build();

    house.put(MAIN, "four");

    assert_eq!(
        house.files.read_whole(&address(MAIN), 4).unwrap().unwrap(),
        b"four"
    );
    assert_eq!(house.files.read_whole(&address(NEW), 4).unwrap(), None);
    assert!(matches!(
        house.files.read_whole(&address(MAIN), 3),
        Err(FilesError::TooLargeToRead { limit: 3, .. })
    ));
}

#[test]
fn a_whole_path_is_found_in_its_root_through_links_too() {
    let house = House::build();

    symlink(house.at("config"), house.at("another-name")).unwrap();

    let inside = |path: &str| {
        house
            .files
            .path_inside("config", &house.at(path))
            .map(|path| path.to_string())
    };

    assert_eq!(inside(MAIN).unwrap(), "printer.cfg");
    assert_eq!(inside("another-name/a/b*.cfg").unwrap(), "a/b*.cfg");
    assert_eq!(inside("outside/secret"), None);
}
