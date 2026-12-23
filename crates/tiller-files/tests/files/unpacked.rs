use std::{
    fs::{self, Permissions},
    os::unix::fs::{PermissionsExt as _, symlink},
};

use tiller_files::{Action, FilesError, InUse, RelativePath, Unpacked};

use crate::{
    house::{House, address},
    packages::{GCODE, as_cura_writes_it, package},
};

fn put_package(house: &House, path: &str, bytes: &[u8]) {
    fs::write(house.at(path), bytes).unwrap();
}

fn unpack(house: &House, name: &str) -> Result<Option<Unpacked>, FilesError> {
    house
        .files
        .unpack_in_place(&RelativePath::parse(name).unwrap())
}

#[test]
fn a_package_already_there_becomes_its_gcode_and_replaces_what_had_the_name() {
    let house = House::build();

    house.put("gcodes/parts/cube.gcode", "older");
    put_package(&house, "gcodes/parts/cube.UFP", &as_cura_writes_it(b""));

    let Unpacked {
        gcode,
        package_stayed,
    } = unpack(&house, "parts/cube.UFP").unwrap().unwrap();

    assert_eq!(gcode.action, Action::MoveFile);
    assert_eq!(gcode.address, address("gcodes/parts/cube.gcode"));
    assert_eq!(gcode.source, Some(address("gcodes/parts/cube.UFP")));
    assert_eq!(gcode.info.size, GCODE.len() as u64);
    assert!(package_stayed.is_none());
    assert_eq!(house.text("gcodes/parts/cube.gcode"), GCODE);
    assert_eq!(house.everything_in("gcodes/parts"), ["cube.gcode"]);
    assert!(unpack(&house, "parts/cube.UFP").unwrap().is_none());
}

#[test]
fn a_refused_package_stays_as_it_is_with_what_had_its_name() {
    let house = House::build();
    let without_model = package(&[("/Metadata/thumbnail.png", b"")]);

    house.put("gcodes/cube.gcode", "older");

    for bytes in [b"PK not really".as_slice(), &without_model] {
        put_package(&house, "gcodes/cube.ufp", bytes);

        assert!(matches!(
            unpack(&house, "cube.ufp"),
            Err(FilesError::PackageUnreadable { .. } | FilesError::PackageWithoutModel(_))
        ));
        assert_eq!(fs::read(house.at("gcodes/cube.ufp")).unwrap(), bytes);
        assert_eq!(house.text("gcodes/cube.gcode"), "older");
        assert_eq!(
            house.everything_in("gcodes"),
            ["cube.gcode", "cube.ufp", "vault"]
        );
    }
}

#[test]
fn a_package_waits_for_the_print_of_the_file_it_would_replace() {
    let house = House::build();

    house.put("gcodes/cube.gcode", "printing");
    put_package(&house, "gcodes/cube.ufp", &as_cura_writes_it(b""));
    house.printing.of(&address("gcodes/cube.gcode"));

    let during = unpack(&house, "cube.ufp");

    assert!(matches!(during, Err(FilesError::InUse)));
    assert_eq!(house.text("gcodes/cube.gcode"), "printing");
    assert_eq!(
        house.everything_in("gcodes"),
        ["cube.gcode", "cube.ufp", "vault"]
    );

    house.printing.set(InUse::Nothing);

    let after = unpack(&house, "cube.ufp");

    assert!(after.unwrap().is_some());
    assert_eq!(house.text("gcodes/cube.gcode"), GCODE);
}

#[test]
fn a_package_never_takes_the_place_of_a_folder() {
    let house = House::build();

    house.put("gcodes/cube.gcode/inside", "");
    put_package(&house, "gcodes/cube.ufp", &as_cura_writes_it(b""));

    assert!(matches!(
        unpack(&house, "cube.ufp"),
        Err(FilesError::AlreadyExists(_))
    ));
    assert_eq!(house.everything_in("gcodes/cube.gcode"), ["inside"]);
    assert!(house.at("gcodes/cube.ufp").exists());
}

#[test]
fn a_linked_package_is_unpacked_beside_the_link_and_stays_where_it_really_is() {
    let house = House::build();

    house.put("config/kept", "");
    put_package(&house, "config/cube.ufp", &as_cura_writes_it(b""));
    put_package(&house, "outside/cube.ufp", &as_cura_writes_it(b""));
    symlink(house.at("config/cube.ufp"), house.at("gcodes/cube.ufp")).unwrap();
    symlink(house.at("outside/cube.ufp"), house.at("gcodes/out.ufp")).unwrap();

    assert!(unpack(&house, "cube.ufp").unwrap().is_some());
    assert!(matches!(
        unpack(&house, "out.ufp"),
        Err(FilesError::LeadsOut(_))
    ));
    assert_eq!(
        house.everything_in("gcodes"),
        ["cube.gcode", "out.ufp", "vault"]
    );
    assert_eq!(house.everything_in("config"), ["cube.ufp", "kept"]);
}

#[test]
fn a_package_that_cannot_be_removed_is_not_told_to_be_gone() {
    let house = House::build();

    house.put("gcodes/open/cube.gcode", "older");
    house.put("gcodes/closed/kept", "");
    put_package(&house, "gcodes/closed/cube.ufp", &as_cura_writes_it(b""));
    symlink(
        house.at("gcodes/open/cube.gcode"),
        house.at("gcodes/closed/cube.gcode"),
    )
    .unwrap();
    fs::set_permissions(house.at("gcodes/closed"), Permissions::from_mode(0o555)).unwrap();

    let unpacked = unpack(&house, "closed/cube.ufp");

    fs::set_permissions(house.at("gcodes/closed"), Permissions::from_mode(0o755)).unwrap();

    let Unpacked {
        gcode,
        package_stayed,
    } = unpacked.unwrap().unwrap();

    assert_eq!(gcode.action, Action::ModifyFile);
    assert_eq!(gcode.source, None);
    assert!(matches!(package_stayed, Some(FilesError::NotPermitted(_))));
    assert_eq!(house.text("gcodes/open/cube.gcode"), GCODE);
    assert!(house.at("gcodes/closed/cube.ufp").exists());
}
