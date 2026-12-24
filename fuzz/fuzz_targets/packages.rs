#![no_main]

use std::{
    alloc::System,
    fs,
    io::{Cursor, Write as _},
    path::PathBuf,
    sync::{Arc, LazyLock},
};

use arbitrary::Unstructured;
use cap::Cap;
use libfuzzer_sys::fuzz_target;
use tiller_files::{Access, Destination, Files, FilesError, InUse, RelativePath, Root, Usage};
use tiller_fuzz::Scratch;
use tiller_gcode::LARGEST_PICTURE_IN_COMMENTS;
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

const MOST_UNPACKED: u64 = 4 * 1024 * 1024;
const MOST_MEMORY: usize = 256 * 1024 * 1024;
const MOST_PARTS: usize = 4;
const LONGEST_CONTENTS: usize = 3 * 4 * 1024 * 1024;
const COMMENTS_AT_MOST: u64 = LARGEST_PICTURE_IN_COMMENTS as u64 * 2;
const UPLOADED_AT_ONCE: usize = 4096;
const THERE_BEFORE: &str = "G28\n";
const NAMES: [&str; 6] = [
    "/3D/model.gcode",
    "3D/model.gcode",
    "/Metadata/thumbnail.png",
    "Metadata/thumbnail.png",
    "/[Content_Types].xml",
    "3D/3dmodel.model",
];
const PICTURE: &[u8] = include_bytes!("../seeds/thumbnails/png");
const END_OF_AN_ENTRY: &[u8] = b"PK\x01\x02";

#[global_allocator]
static MEMORY: Cap<System> = Cap::new(System, usize::MAX);

#[derive(Debug)]
struct Idle;

impl Usage for Idle {
    fn in_use(&self) -> InUse {
        InUse::Nothing
    }
}

struct House {
    files: Arc<Files>,
    gcodes: PathBuf,
}

static SCRATCH: LazyLock<Scratch> = LazyLock::new(Scratch::new);

static HOUSE: LazyLock<House> = LazyLock::new(|| {
    let gcodes = SCRATCH.path().join("gcodes");

    fs::create_dir(&gcodes).unwrap();

    let root = Root::new("gcodes", &gcodes, Access::ReadWrite);
    let files = Files::open([root], [], Arc::new(Idle)).unpacking_at_most(MOST_UNPACKED);

    files.leave_free(0);

    House {
        files: Arc::new(files),
        gcodes,
    }
});

impl House {
    fn holds(&self) -> Vec<(String, Vec<u8>)> {
        let mut held = fs::read_dir(&self.gcodes)
            .unwrap()
            .map(|entry| entry.unwrap())
            .filter(|entry| entry.file_type().unwrap().is_file())
            .map(|entry| {
                let name = entry.file_name().into_string().unwrap();

                (name, fs::read(entry.path()).unwrap())
            })
            .collect::<Vec<_>>();

        held.sort();
        held
    }

    fn empty(&self) {
        for entry in fs::read_dir(&self.gcodes).unwrap() {
            let entry = entry.unwrap();

            if entry.file_type().unwrap().is_dir() {
                fs::remove_dir_all(entry.path()).unwrap();
            } else {
                fs::remove_file(entry.path()).unwrap();
            }
        }
    }

    fn upload(&self, package: &[u8]) -> Result<(), FilesError> {
        let mut upload = self.files.receive("gcodes", &RelativePath::default())?;

        for portion in package.chunks(UPLOADED_AT_ONCE) {
            upload.write(portion)?;
        }

        let destination = Destination {
            root: "gcodes".to_owned(),
            folder: RelativePath::default(),
            name: RelativePath::parse("cube.ufp").unwrap(),
            checksum: None,
        };

        upload.finish(&destination)?;

        Ok(())
    }
}

fn contents(parts: &mut Unstructured<'_>) -> arbitrary::Result<Vec<u8>> {
    if parts.ratio(1, 4)? {
        return Ok(PICTURE.to_vec());
    }

    let length = parts.int_in_range(0..=64)?;
    let piece = parts.bytes(length.min(parts.len()))?;
    let times = if parts.ratio(1, 8)? {
        parts.int_in_range(0..=1 << 20)?
    } else {
        parts.int_in_range(0..=4)?
    };

    Ok(piece
        .iter()
        .copied()
        .cycle()
        .take((piece.len().saturating_mul(times)).min(LONGEST_CONTENTS))
        .collect())
}

fn zipped(parts: &mut Unstructured<'_>) -> arbitrary::Result<Vec<u8>> {
    let mut package = ZipWriter::new(Cursor::new(Vec::new()));

    for _ in 0..parts.int_in_range(0..=MOST_PARTS)? {
        let name = *parts.choose(&NAMES)?;
        let method = if parts.arbitrary()? {
            CompressionMethod::Deflated
        } else {
            CompressionMethod::Stored
        };
        let options = SimpleFileOptions::default()
            .compression_method(method)
            .large_file(parts.ratio(1, 16)?);
        let contents = contents(parts)?;

        if package.start_file(name, options).is_ok() {
            package.write_all(&contents).unwrap();
        }
    }

    Ok(package.finish().unwrap().into_inner())
}

fn lied_about(parts: &mut Unstructured<'_>, mut package: Vec<u8>) -> arbitrary::Result<Vec<u8>> {
    for _ in 0..parts.int_in_range(0..=3)? {
        let entries = package
            .windows(END_OF_AN_ENTRY.len())
            .enumerate()
            .filter(|(_, window)| *window == END_OF_AN_ENTRY)
            .map(|(at, _)| at)
            .collect::<Vec<_>>();

        let at = if entries.is_empty() || parts.arbitrary()? {
            parts.int_in_range(0..=package.len())?
        } else {
            *parts.choose(&entries)? + parts.int_in_range(0..=45)?
        };
        let said = if parts.arbitrary()? {
            parts.arbitrary::<u32>()?
        } else {
            u32::MAX - parts.int_in_range(0..=1)?
        };

        for (place, byte) in package.iter_mut().skip(at).zip(said.to_le_bytes()) {
            *place = byte;
        }
    }

    Ok(package)
}

fn made_up(input: &[u8]) -> arbitrary::Result<Vec<u8>> {
    let mut parts = Unstructured::new(input);

    let package = zipped(&mut parts)?;

    lied_about(&mut parts, package)
}

fn is_the_gcode_of_a_package(held: &[(String, Vec<u8>)]) -> bool {
    matches!(
        held,
        [(name, gcode)] if name == "cube.gcode"
            && gcode.len() as u64 <= MOST_UNPACKED + COMMENTS_AT_MOST
    )
}

fuzz_target!(|input: &[u8]| {
    let Some((mode, input)) = input.split_first() else {
        return;
    };
    let package = if mode % 2 == 0 {
        input.to_vec()
    } else {
        let Ok(package) = made_up(input) else {
            return;
        };

        package
    };

    let house = &*HOUSE;

    MEMORY
        .set_limit(MEMORY.allocated().saturating_add(MOST_MEMORY))
        .unwrap();

    house.empty();
    fs::write(house.gcodes.join("cube.gcode"), THERE_BEFORE).unwrap();

    let uploaded = house.upload(&package);
    let after_the_upload = house.holds();

    match &uploaded {
        Ok(()) => assert!(is_the_gcode_of_a_package(&after_the_upload)),
        Err(_) => assert_eq!(
            after_the_upload,
            [("cube.gcode".to_owned(), THERE_BEFORE.as_bytes().to_vec())]
        ),
    }

    house.empty();
    fs::write(house.gcodes.join("cube.ufp"), &package).unwrap();

    let path = RelativePath::parse("cube.ufp").unwrap();
    let fits = house.files.refuse_unless_package_fits(&path);
    let unpacked = house.files.unpack_in_place(&path);
    let after_unpacking = house.holds();

    match unpacked {
        Ok(found) => {
            assert!(found.is_some_and(|unpacked| unpacked.package_stayed.is_none()));
            assert!(fits.is_ok(), "{fits:?}");
            assert!(uploaded.is_ok(), "{uploaded:?}");
            assert_eq!(after_unpacking, after_the_upload);
        }

        Err(refusal) => {
            assert!(uploaded.is_err(), "{refusal:?}");
            assert_eq!(after_unpacking, [("cube.ufp".to_owned(), package)]);
        }
    }

    MEMORY.set_limit(usize::MAX).unwrap();
});
