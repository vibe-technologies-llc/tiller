pub const RED_JPEG: &[u8] = include_bytes!("test_pictures/red.jpg");
pub const FIVE_RED_THEN_FIVE_BLUE: &[u8] = include_bytes!("test_pictures/red_then_blue.mp4");
pub const SIZE: (usize, usize) = (64, 48);

const HEAD: usize = 8;

pub fn as_tillerd_sends_it(film: &'static [u8]) -> Vec<Vec<u8>> {
    let mut pieces = Vec::new();
    let mut piece = Vec::new();
    let mut rest = film;

    while let Some((length, _)) = rest.split_first_chunk::<4>() {
        let length = u32::from_be_bytes(*length) as usize;
        let (one, after) = rest.split_at(length);

        piece.extend_from_slice(one);
        rest = after;

        if matches!(&one[4..HEAD], b"moov" | b"mdat") {
            pieces.push(std::mem::take(&mut piece));
        }
    }

    pieces
}
