use std::io::{Cursor, Write as _};

use png::{BitDepth, ColorType, Encoder};
use tiller_files::{Access, Files, FilesError, InUse, Received, RelativePath, Root, Upload};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use crate::house::{House, address, destination};

const MODEL: &str = "/3D/model.gcode";
const PICTURE: &str = "/Metadata/thumbnail.png";
pub const GCODE: &str = ";Generated with Cura_SteamEngine 5.10.0\nG28\nG1 X10 E1\n";

fn png(side: u32) -> Vec<u8> {
    let mut png = Vec::new();

    let mut encoder = Encoder::new(&mut png, side, side);

    encoder.set_color(ColorType::Grayscale);
    encoder.set_depth(BitDepth::Eight);

    let mut writer = encoder.write_header().unwrap();

    writer
        .write_image_data(&vec![7; (side * side) as usize])
        .unwrap();
    writer.finish().unwrap();

    png
}

pub fn package(parts: &[(&str, &[u8])]) -> Vec<u8> {
    let mut package = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    for (name, contents) in parts {
        package.start_file(*name, options).unwrap();
        package.write_all(contents).unwrap();
    }

    package.finish().unwrap().into_inner()
}

pub fn as_cura_writes_it(picture: &[u8]) -> Vec<u8> {
    package(&[
        (MODEL, GCODE.as_bytes()),
        ("/[Content_Types].xml", b"<Types/>"),
        (PICTURE, picture),
        ("/_rels/.rels", b"<Relationships/>"),
    ])
}

fn upload_of(house: &House, root: &str, bytes: &[u8]) -> Upload {
    let mut upload = house.files.receive(root, &RelativePath::default()).unwrap();

    upload.write(bytes).unwrap();

    upload
}

fn arrive(house: &House, to: &str, bytes: &[u8]) -> Result<Received, FilesError> {
    let destination = destination(to);

    upload_of(house, &destination.root, bytes).finish(&destination)
}

fn refusal(house: &House, bytes: &[u8]) -> FilesError {
    let refusal = arrive(house, "gcodes/cube.ufp", bytes).unwrap_err();

    assert_eq!(house.everything_in("gcodes"), ["vault"]);

    refusal
}

pub fn saying_its_model_unpacks_to(bytes: u32, package: &[u8]) -> Vec<u8> {
    let mut lying = package.to_vec();
    let size = find(package, b"PK\x01\x02") + 24;

    lying[size..size + 4].copy_from_slice(&bytes.to_le_bytes());

    lying
}

fn find(bytes: &[u8], mark: &[u8]) -> usize {
    bytes
        .windows(mark.len())
        .position(|window| window == mark)
        .unwrap()
}

#[test]
fn a_package_arrives_as_its_gcode_with_the_picture_at_its_head() {
    let house = House::build();

    let received = arrive(&house, "gcodes/Cube.UFP", &as_cura_writes_it(&png(48))).unwrap();

    let gcode = house.text("gcodes/Cube.gcode");
    let path = RelativePath::parse("Cube.gcode").unwrap();
    let mut read = house.files.read_gcode(&path).unwrap().unwrap();

    let sides = read
        .keep_pictures()
        .iter()
        .map(|picture| (picture.width, picture.height))
        .collect::<Vec<_>>();

    assert_eq!(received.file.address, address("gcodes/Cube.gcode"));
    assert_eq!(received.file.info.size, gcode.len() as u64);
    assert!(gcode.starts_with(";\n; thumbnail begin 48x48 "), "{gcode}");
    assert!(gcode.ends_with(&format!("; thumbnail end\n;\n{GCODE}")));
    assert_eq!(read.metadata.slicer.as_deref(), Some("Cura"));
    assert_eq!(sides, [(32, 32), (48, 48)]);
    assert_eq!(
        house.everything_in("gcodes"),
        [".thumbs", "Cube.gcode", "vault"]
    );
}

#[test]
fn part_names_without_a_leading_slash_are_read_too_and_a_picture_is_not_needed() {
    let house = House::build();

    let bytes = package(&[("3D/model.gcode", GCODE.as_bytes())]);

    arrive(&house, "gcodes/cube.ufp", &bytes).unwrap();

    assert_eq!(house.text("gcodes/cube.gcode"), GCODE);
}

#[test]
fn a_picture_that_is_no_png_is_left_behind_and_the_gcode_kept() {
    let house = House::build();
    let too_long = vec![0; 3 * 1024 * 1024];

    for picture in [b"\xff\xd8\xff".as_slice(), b"", &too_long] {
        arrive(&house, "gcodes/cube.ufp", &as_cura_writes_it(picture)).unwrap();

        assert_eq!(house.text("gcodes/cube.gcode"), GCODE);
    }
}

#[test]
fn a_package_that_cannot_be_read_leaves_nothing() {
    let house = House::build();

    let whole = as_cura_writes_it(&png(48));
    let without_model = package(&[(PICTURE, &png(48))]);
    let mut damaged = whole.clone();

    damaged[find(&whole, b"PK\x01\x02") + 16] ^= 1;

    for bytes in [b"G28".as_slice(), b"", &whole[..whole.len() - 30]] {
        assert!(matches!(
            refusal(&house, bytes),
            FilesError::PackageUnreadable { name, .. } if name == "gcodes/cube.ufp"
        ));
    }

    assert!(matches!(
        refusal(&house, &without_model),
        FilesError::PackageWithoutModel(_)
    ));
    assert!(matches!(
        refusal(&house, &damaged),
        FilesError::PackageDamaged { .. }
    ));
}

#[test]
fn a_package_that_would_swell_past_reason_is_stopped() {
    let house = House::build();
    let bomb = package(&[(MODEL, &vec![b'\n'; 20 * 1024 * 1024])]);
    let limit = 100 * bomb.len() as u64 + 16 * 1024 * 1024;

    assert!(limit < 20 * 1024 * 1024, "{limit}");
    assert!(matches!(
        refusal(&house, &bomb),
        FilesError::PackageTooLarge { limit: told, .. } if told == limit
    ));
}

#[test]
fn a_package_that_holds_more_than_it_says_is_damaged() {
    let house = House::build();
    let lying = saying_its_model_unpacks_to(10, &as_cura_writes_it(b""));

    assert!(matches!(
        refusal(&house, &lying),
        FilesError::PackageDamaged { .. }
    ));
}

#[test]
fn a_package_unpacks_to_no_more_than_the_server_would_take_in() {
    let house = House::build();
    let files = std::sync::Arc::new(
        Files::open(
            [Root::new("gcodes", house.at("gcodes"), Access::ReadWrite)],
            [],
            house.printing.clone(),
        )
        .unpacking_at_most(10),
    );
    let mut upload = files.receive("gcodes", &RelativePath::default()).unwrap();

    upload.write(&as_cura_writes_it(b"")).unwrap();

    assert!(matches!(
        upload.finish(&destination("gcodes/cube.ufp")),
        Err(FilesError::PackageTooLarge { limit: 10, .. })
    ));
    assert_eq!(house.everything_in("gcodes"), ["vault"]);
}

#[test]
fn an_index_no_package_needs_is_not_read_into_memory() {
    let house = House::build();

    let names = (0..30_000)
        .map(|number| format!("part-{number:060}"))
        .collect::<Vec<_>>();
    let crowded = package(
        &names
            .iter()
            .map(|name| (name.as_str(), b"".as_slice()))
            .collect::<Vec<_>>(),
    );
    let whole = as_cura_writes_it(b"");
    let end = whole.len() - 22;

    let mut with_the_large_form = whole[..end].to_vec();

    with_the_large_form.extend_from_slice(b"PK\x06\x07");
    with_the_large_form.extend_from_slice(&[0; 16]);
    with_the_large_form.extend_from_slice(&whole[end..]);

    for bytes in [crowded, with_the_large_form] {
        assert!(matches!(
            refusal(&house, &bytes),
            FilesError::PackageIndexTooLarge(_)
        ));
    }
}

#[test]
fn a_package_does_not_replace_the_gcode_being_printed() {
    let house = House::build();
    let package = as_cura_writes_it(b"");

    house.put("gcodes/cube.gcode", "printing");
    house.printing.of(&address("gcodes/cube.gcode"));

    let early = house
        .files
        .refuse_upload_over_what_is_in_use(&destination("gcodes/cube.ufp"));
    let late = arrive(&house, "gcodes/cube.ufp", &package);

    assert!(matches!(early, Err(FilesError::Loaded)));
    assert!(matches!(late, Err(FilesError::Loaded)));
    assert_eq!(house.text("gcodes/cube.gcode"), "printing");
    assert_eq!(house.everything_in("gcodes"), ["cube.gcode", "vault"]);

    house.printing.set(InUse::Nothing);
    arrive(&house, "gcodes/cube.ufp", &package).unwrap();

    assert_eq!(house.text("gcodes/cube.gcode"), GCODE);
}

#[test]
fn only_a_package_for_the_gcodes_is_unpacked() {
    let house = House::build();

    arrive(&house, "config/cube.ufp", b"PK").unwrap();

    assert!(!destination("config/cube.ufp").is_a_package());
    assert!(destination("gcodes/cube.uFp").is_a_package());
    assert!(!destination("gcodes/.ufp").is_a_package());
    assert_eq!(house.text("config/cube.ufp"), "PK");
}
