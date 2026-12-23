use bytes::{Bytes, BytesMut};

const USUAL_HUFFMAN_TABLES: &[u8] = include_bytes!("jpeg/huffman_tables.bin");

const MARKER: u8 = 0xff;
const START: u8 = 0xd8;
const HUFFMAN_TABLES: u8 = 0xc4;
const SCAN: u8 = 0xda;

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
