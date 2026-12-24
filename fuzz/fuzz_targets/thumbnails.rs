#![no_main]

use std::io::Cursor;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use libfuzzer_sys::fuzz_target;
use tiller_gcode::{ImageFormat, Thumbnail, miniature_of, read_metadata, thumbnail_comments};

const PER_LINE: usize = 78;
const LONGEST_SIDE: u32 = 4096;
const SIDE_OF_A_MINIATURE: u32 = 32;

fn read_back(gcode: &str) -> Vec<Thumbnail> {
    read_metadata(Cursor::new(gcode)).unwrap().thumbnails
}

fn as_a_slicer_writes_it(picture: &[u8]) -> String {
    let encoded = STANDARD.encode(picture);

    let lines = encoded
        .as_bytes()
        .chunks(PER_LINE)
        .flat_map(|line| ["; ", str::from_utf8(line).unwrap(), "\n"])
        .collect::<String>();

    format!(
        "; thumbnail begin 32x32 {}\n{lines}; thumbnail end\nG28\n",
        encoded.len()
    )
}

fn assert_is_a_miniature(miniature: &Thumbnail) {
    assert_eq!(miniature.format, ImageFormat::Png);
    assert_eq!(
        [miniature.width, miniature.height],
        [SIDE_OF_A_MINIATURE; 2]
    );
}

fuzz_target!(|picture: &[u8]| {
    let found = read_back(&as_a_slicer_writes_it(picture));

    for thumbnail in &found {
        for side in [thumbnail.width, thumbnail.height] {
            assert!((1..=LONGEST_SIDE).contains(&side));
        }
    }

    if let Some(miniature) = miniature_of(&found) {
        assert_is_a_miniature(&miniature);
    }

    if let Some(comments) = thumbnail_comments(picture.to_vec()) {
        assert_eq!(read_back(&format!("{comments}G28\n")), found);
        assert_eq!(found[0].bytes, picture);
    }
});
