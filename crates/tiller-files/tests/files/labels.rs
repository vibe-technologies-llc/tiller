use std::sync::Arc;

use rustix::fs::statvfs;
use tiller_files::{Access, Files, FilesError, Received, RelativePath, Root};

use crate::{
    house::{House, address, another_disk, destination},
    packages::package,
};

const MEBIBYTE: usize = 1024 * 1024;
const GCODE: &str = ";Generated with Cura_SteamEngine 5.10.0\nM83\n;LAYER:0\n;MESH:cube.stl\n\
                     G1 X10 Y10\nG1 X20 Y20 E1\n;TIME_ELAPSED:3\nG1 Z50\n";

const LABELLED: &str = ";Generated with Cura_SteamEngine 5.10.0\n\
    EXCLUDE_OBJECT_DEFINE NAME=cube_stl CENTER=15.000,15.000 POLYGON=[[20,20],[10,10]]\n\
    M83\n;LAYER:0\n;MESH:cube.stl\nEXCLUDE_OBJECT_START NAME=cube_stl\nG1 X10 Y10\n\
    G1 X20 Y20 E1\nEXCLUDE_OBJECT_END NAME=cube_stl\n;TIME_ELAPSED:3\nG1 Z50\n";

fn gcodes_of(house: &House) -> Files {
    Files::open(
        [
            Root::new("gcodes", house.at("gcodes"), Access::ReadWrite),
            Root::new("config", house.at("config"), Access::ReadWrite),
        ],
        [],
        house.printing.clone(),
    )
}

fn arrive(files: Files, to: &str, bytes: &[u8]) -> Received {
    let destination = destination(to);
    let mut upload = Arc::new(files)
        .receive(&destination.root, &RelativePath::default())
        .unwrap();

    upload.write(bytes).unwrap();
    upload.finish(&destination).unwrap()
}

#[test]
fn gcode_gets_its_labels_as_it_arrives_and_nothing_is_left_beside_it() {
    let house = House::build();

    let received = arrive(
        gcodes_of(&house).labelling_objects(true),
        "gcodes/cube.gcode",
        GCODE.as_bytes(),
    );

    assert_eq!(house.text("gcodes/cube.gcode"), LABELLED);
    assert_eq!(received.file.address, address("gcodes/cube.gcode"));
    assert_eq!(received.file.info.size, LABELLED.len() as u64);
    assert!(received.not_labelled.is_none());
    assert_eq!(house.everything_in("gcodes"), ["cube.gcode", "vault"]);
}

#[test]
fn gcode_out_of_a_package_gets_its_labels_too() {
    let house = House::build();
    let package = package(&[("/3D/model.gcode", GCODE.as_bytes())]);

    arrive(
        gcodes_of(&house).labelling_objects(true),
        "gcodes/cube.ufp",
        &package,
    );

    assert_eq!(house.text("gcodes/cube.gcode"), LABELLED);
    assert_eq!(house.everything_in("gcodes"), ["cube.gcode", "vault"]);
}

#[test]
fn what_is_not_to_be_labelled_stays_byte_for_byte() {
    let house = House::build();
    let files = |labels| gcodes_of(&house).labelling_objects(labels);

    for (labels, to, contents) in [
        (false, "gcodes/off.gcode", GCODE),
        (true, "gcodes/labelled.gcode", LABELLED),
        (true, "gcodes/notes.txt", GCODE),
        (true, "config/cube.gcode", GCODE),
    ] {
        let received = arrive(files(labels), to, contents.as_bytes());

        assert_eq!(house.text(to), contents, "{to}");
        assert!(received.not_labelled.is_none());
    }

    assert!(files(true).is_rewritten_on_arrival(&destination("gcodes/a.gcode")));
    assert!(!files(false).is_rewritten_on_arrival(&destination("gcodes/a.gcode")));
    assert!(!files(true).is_rewritten_on_arrival(&destination("config/a.gcode")));
}

#[test]
fn an_upload_that_cannot_be_labelled_is_kept_as_it_came() {
    let disk = another_disk(&std::env::temp_dir());
    let house = House::within(disk.path());

    let padding = format!(";{}\n", "x".repeat(60_000));
    let gcode = format!("{GCODE}{}", padding.repeat(24 * MEBIBYTE / padding.len()));
    let space = statvfs(disk.path()).unwrap();
    let room_for_one_and_a_half = 36 * MEBIBYTE as u64;

    let files = gcodes_of(&house)
        .labelling_objects(true)
        .leaving_free(space.f_bavail * space.f_frsize - room_for_one_and_a_half);
    let received = arrive(files, "gcodes/cube.gcode", gcode.as_bytes());

    assert!(matches!(received.not_labelled, Some(FilesError::NoRoom)));
    assert!(house.text("gcodes/cube.gcode").eq(&gcode));
    assert_eq!(house.everything_in("gcodes"), ["cube.gcode", "vault"]);
}
