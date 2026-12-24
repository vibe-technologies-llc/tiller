use std::ops::RangeInclusive;

use bytes::{Bytes, BytesMut};

const USUAL_HUFFMAN_TABLES: &[u8] = include_bytes!("jpeg/huffman_tables.bin");

const MARKER: u8 = 0xff;
const START: u8 = 0xd8;
const HUFFMAN_TABLES: u8 = 0xc4;
const SCAN: u8 = 0xda;
const FRAMES: RangeInclusive<u8> = 0xc0..=0xcf;
const NO_FRAMES: [u8; 3] = [HUFFMAN_TABLES, 0xc8, 0xcc];

pub fn whole(picture: Bytes) -> Option<Bytes> {
    let mut rest = picture.get(2..)?;

    if picture[..2] != [MARKER, START] {
        return None;
    }

    loop {
        let [MARKER, marker, high, low, ..] = *rest else {
            return None;
        };

        match marker {
            HUFFMAN_TABLES => return Some(picture),
            SCAN => return Some(with_tables_before(&picture, picture.len() - rest.len())),
            _ => {}
        }

        let length = usize::from(u16::from_be_bytes([high, low]));

        rest = rest.get(2 + length..)?;
    }
}

pub fn size(picture: &[u8]) -> Option<(u32, u32)> {
    let mut rest = picture.strip_prefix(&[MARKER, START])?;

    loop {
        let [MARKER, marker, high, low, ..] = *rest else {
            return None;
        };

        if begins_a_frame(marker) {
            let [_, _, _, _, _precision, height @ .., _, _] = rest.first_chunk::<11>()?;
            let [height_high, height_low, width_high, width_low] = *height;

            return Some((
                u16::from_be_bytes([width_high, width_low]).into(),
                u16::from_be_bytes([height_high, height_low]).into(),
            ));
        }

        if marker == SCAN {
            return None;
        }

        let length = usize::from(u16::from_be_bytes([high, low]));

        rest = rest.get(2 + length..)?;
    }
}

fn begins_a_frame(marker: u8) -> bool {
    FRAMES.contains(&marker) && !NO_FRAMES.contains(&marker)
}

fn with_tables_before(picture: &Bytes, scan: usize) -> Bytes {
    let mut whole = BytesMut::with_capacity(picture.len() + USUAL_HUFFMAN_TABLES.len());

    whole.extend_from_slice(&picture[..scan]);
    whole.extend_from_slice(USUAL_HUFFMAN_TABLES);
    whole.extend_from_slice(&picture[scan..]);
    whole.freeze()
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: [u8; 8] = [0xff, 0xd8, 0xff, 0xe0, 0, 4, 1, 2];
    const TABLES: [u8; 5] = [0xff, 0xc4, 0, 3, 9];
    const PICTURE: [u8; 8] = [0xff, 0xda, 0, 3, 7, 1, 2, 3];

    #[test]
    fn a_picture_without_its_tables_is_given_the_usual_ones() {
        let bare = [&HEAD[..], &PICTURE].concat();
        let completed = whole(bare.into()).unwrap();

        assert_eq!(
            completed,
            [&HEAD[..], USUAL_HUFFMAN_TABLES, &PICTURE].concat()
        );
        assert_eq!(whole(completed.clone()), Some(completed));
    }

    #[test]
    fn a_picture_with_its_tables_is_passed_on_untouched() {
        let picture = Bytes::from([&HEAD[..], &TABLES, &PICTURE].concat());

        assert_eq!(whole(picture.clone()), Some(picture));
    }

    #[test]
    fn the_size_of_a_picture_stands_before_its_scan() {
        let frame = [0xff, 0xc0, 0, 11, 8, 0x02, 0xd0, 0x05, 0x00, 1, 1, 0x11, 0];
        let picture = [&HEAD[..], &TABLES, &frame, &PICTURE].concat();

        assert_eq!(size(&picture), Some((1280, 720)));
        assert_eq!(size(&[&HEAD[..], &TABLES, &PICTURE].concat()), None);
        assert_eq!(size(&picture[..18]), None);
        assert_eq!(size(b""), None);
    }

    #[test]
    fn what_is_cut_off_or_no_picture_is_none() {
        let picture = [&HEAD[..], &PICTURE].concat();

        for broken in [
            &picture[..0],
            &picture[..3],
            &picture[..8],
            b"<html></html>",
        ] {
            assert_eq!(whole(Bytes::copy_from_slice(broken)), None, "{broken:?}");
        }
    }
}
