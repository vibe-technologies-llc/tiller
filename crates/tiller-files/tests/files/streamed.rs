use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, Cursor, Read as _, Write},
    os::unix::fs::{PermissionsExt as _, symlink},
};

use tiller_files::{Address, FilesError};
use zip::{CompressionMethod, ZipArchive};

use crate::house::{House, address};

#[derive(Default)]
struct Watched<F> {
    written: Vec<u8>,
    meddle: Option<F>,
}

impl<F: FnOnce()> Write for Watched<F> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if let Some(meddle) = self.meddle.take() {
            meddle();
        }

        self.written.extend_from_slice(bytes);

        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn addresses(items: &[&str]) -> Vec<Address> {
    items.iter().map(|item| address(item)).collect()
}

fn held(bytes: &[u8]) -> BTreeMap<String, (CompressionMethod, Vec<u8>)> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut held = BTreeMap::new();

    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let mut contents = Vec::new();

        entry.read_to_end(&mut contents).unwrap();
        held.insert(
            entry.name().unwrap().to_string(),
            (entry.compression(), contents),
        );
    }

    held
}

fn everything_below(house: &House) -> Vec<String> {
    let mut waiting = vec![String::new()];
    let mut found = Vec::new();

    while let Some(folder) = waiting.pop() {
        for name in house.everything_in(&folder) {
            let path = format!("{folder}{name}");

            if fs::symlink_metadata(house.at(&path)).unwrap().is_dir() {
                waiting.push(format!("{path}/"));
            }

            found.push(path);
        }
    }

    found.sort();

    found
}

fn broken_off(house: &House, items: &[&str], meddle: impl FnOnce()) -> (FilesError, Vec<u8>) {
    let mut into = Watched {
        written: Vec::new(),
        meddle: Some(meddle),
    };

    let error = house
        .files
        .stream_archive(&addresses(items), &mut into)
        .unwrap_err();

    (error, into.written)
}

#[test]
fn a_streamed_archive_holds_every_byte_and_leaves_nothing_behind() {
    let house = House::build();
    let noise = (0..3_000_000_u32)
        .flat_map(|at| at.wrapping_mul(2_654_435_761).to_le_bytes())
        .collect::<Vec<_>>();

    house.put("gcodes/a.gcode", &"G1 X1\n".repeat(100_000));
    house.put("gcodes/folder/deep/b.gcode", "G28");
    house.put("gcodes/folder/empty", "");
    fs::write(house.at("gcodes/film.MP4"), &noise).unwrap();

    let before = everything_below(&house);

    let mut into = Vec::new();

    house
        .files
        .stream_archive(
            &addresses(&["gcodes/a.gcode", "gcodes/folder", "gcodes/film.MP4"]),
            &mut into,
        )
        .unwrap();

    let held = held(&into);
    let as_it_was = |name: &str| {
        (
            held[name].0,
            held[name].1 == fs::read(house.at(name)).unwrap(),
        )
    };

    assert_eq!(
        held.keys().collect::<Vec<_>>(),
        [
            "gcodes/a.gcode",
            "gcodes/film.MP4",
            "gcodes/folder/deep/b.gcode",
            "gcodes/folder/empty",
        ]
    );
    assert_eq!(
        as_it_was("gcodes/a.gcode"),
        (CompressionMethod::Deflated, true)
    );
    assert_eq!(
        as_it_was("gcodes/film.MP4"),
        (CompressionMethod::Stored, true)
    );
    assert!(as_it_was("gcodes/folder/deep/b.gcode").1);
    assert!(as_it_was("gcodes/folder/empty").1);
    assert!(into.len() < noise.len() + 100_000);
    assert_eq!(everything_below(&house), before);
}

#[test]
fn a_streamed_archive_leaves_out_what_the_other_archive_leaves_out() {
    let house = House::build();

    house.put("config/printer.cfg", "[mcu]");
    house.put("gcodes/vault/key", "key");
    house.put("gcodes/locked", "locked");
    symlink(house.at("outside/secret"), house.at("config/client.cfg")).unwrap();
    symlink(house.at("outside"), house.at("config/usb")).unwrap();
    symlink(house.at("config/printer.cfg"), house.at("config/again.cfg")).unwrap();
    fs::set_permissions(house.at("gcodes/locked"), fs::Permissions::from_mode(0o000)).unwrap();

    let items = addresses(&[
        "config/printer.cfg",
        "config",
        "gcodes",
        "config/printer.cfg",
    ]);

    let mut streamed = Vec::new();

    house.files.stream_archive(&items, &mut streamed).unwrap();
    house
        .files
        .archive(&items, &address("config/all.zip"), false)
        .unwrap_or_else(|error| panic!("{error}"));

    let written = fs::read(house.at("config/all.zip")).unwrap();
    let names = |bytes: &[u8]| held(bytes).into_keys().collect::<Vec<_>>();

    assert_eq!(names(&streamed), ["config/printer.cfg"]);
    assert_eq!(names(&written), names(&streamed));
}

#[test]
fn a_selection_is_refused_for_the_reasons_an_archive_is() {
    let house = House::build();

    house.put("config/a.cfg", "a");
    house.put("gcodes/vault/key", "key");
    house.put("gcodes/locked", "locked");
    symlink(house.at("outside/secret"), house.at("config/client.cfg")).unwrap();
    fs::set_permissions(house.at("gcodes/locked"), fs::Permissions::from_mode(0o000)).unwrap();

    let refused = |items: &[&str]| house.files.check_selection(&addresses(items)).unwrap_err();

    assert!(matches!(refused(&[]), FilesError::NothingToArchive));
    assert!(matches!(
        refused(&["config/a.cfg", "config/none"]),
        FilesError::Missing(_)
    ));
    assert!(matches!(
        refused(&["config/client.cfg"]),
        FilesError::LeadsOut(_)
    ));
    assert!(matches!(
        refused(&["gcodes/vault"]),
        FilesError::Reserved { .. }
    ));
    assert!(matches!(
        refused(&["gcodes/locked"]),
        FilesError::NotPermitted(_)
    ));
    assert!(matches!(
        refused(&["nowhere/a"]),
        FilesError::UnknownRoot(_)
    ));
    assert!(
        house
            .files
            .check_selection(&addresses(&["config/a.cfg", "config", "gcodes"]))
            .is_ok()
    );
    assert!(matches!(
        house.files.stream_archive(&[], Vec::new()),
        Err(FilesError::NothingToArchive)
    ));
}

#[test]
fn a_file_that_shrinks_under_the_archive_breaks_it_off() {
    let house = House::build();

    house.put("gcodes/a.gcode", &"a".repeat(100_000));

    let (error, written) = broken_off(&house, &["gcodes/a.gcode"], || {
        File::options()
            .write(true)
            .open(house.at("gcodes/a.gcode"))
            .unwrap()
            .set_len(10)
            .unwrap();
    });

    assert!(matches!(error, FilesError::ChangedMeanwhile(_)), "{error}");
    assert!(ZipArchive::new(Cursor::new(written)).is_err());
}

#[test]
fn what_vanishes_before_its_turn_breaks_the_archive_off() {
    for (items, gone) in [
        (
            ["gcodes/a.gcode", "gcodes/b.gcode"].as_slice(),
            "gcodes/b.gcode",
        ),
        (&["gcodes/folder"], "gcodes/folder/b.gcode"),
        (&["gcodes/folder"], "gcodes/folder/sub"),
    ] {
        let house = House::build();

        house.put("gcodes/a.gcode", "a");
        house.put("gcodes/b.gcode", "b");
        house.put("gcodes/folder/a.gcode", "a");
        house.put("gcodes/folder/b.gcode", "b");
        house.put("gcodes/folder/sub/c.gcode", "c");

        let (error, written) = broken_off(&house, items, || {
            let gone = house.at(gone);

            fs::remove_file(&gone)
                .or_else(|_| fs::remove_dir_all(&gone))
                .unwrap();
        });

        assert!(
            matches!(
                error,
                FilesError::Missing(_) | FilesError::ChangedMeanwhile(_)
            ),
            "{gone}: {error}"
        );
        assert!(ZipArchive::new(Cursor::new(written)).is_err(), "{gone}");
    }
}

#[test]
fn a_writer_that_fails_gets_no_end_of_an_archive() {
    struct FailsOnce {
        written: Vec<u8>,
        writes: usize,
    }

    impl Write for FailsOnce {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.writes += 1;

            if self.writes == 3 {
                return Err(io::ErrorKind::BrokenPipe.into());
            }

            self.written.extend_from_slice(bytes);

            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    let house = House::build();

    house.put("gcodes/a.gcode", &"a".repeat(100_000));

    let mut into = FailsOnce {
        written: Vec::new(),
        writes: 0,
    };

    let packed = house
        .files
        .stream_archive(&addresses(&["gcodes/a.gcode"]), &mut into);

    assert!(packed.is_err());
    assert_eq!(into.writes, 3);
}
