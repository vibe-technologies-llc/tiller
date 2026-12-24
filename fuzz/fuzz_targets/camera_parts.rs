#![no_main]

use libfuzzer_sys::fuzz_target;
use tiller_link::Parts;

const KIND: &str = "multipart/x-mixed-replace;boundary=ffmpeg";

#[derive(Debug, PartialEq, Eq)]
struct Found {
    pictures: Vec<Vec<u8>>,
    was_refused: bool,
}

fn read_in_pieces_of(length: usize, largest: usize, stream: &[u8]) -> Found {
    let mut parts = Parts::announced_in(KIND, largest).expect("the kind of a stream of pictures");
    let mut found = Found {
        pictures: Vec::new(),
        was_refused: false,
    };

    for piece in stream.chunks(length) {
        parts.take(piece);

        loop {
            match parts.next_picture() {
                Ok(Some(picture)) => {
                    assert!(picture.len() <= largest);

                    found.pictures.push(picture);
                }

                Ok(None) => break,

                Err(_) => {
                    found.was_refused = true;
                    return found;
                }
            }
        }
    }

    found
}

fuzz_target!(|input: &[u8]| {
    let [largest, step, stream @ ..] = input else {
        return;
    };
    let largest = usize::from(*largest) * 4;

    let _it_is_one_or_not = Parts::announced_in(&String::from_utf8_lossy(stream), largest);

    let at_once = read_in_pieces_of(stream.len().max(1), largest, stream);
    let bit_by_bit = read_in_pieces_of(usize::from(*step) + 1, largest, stream);

    assert_eq!(bit_by_bit, at_once);
});
