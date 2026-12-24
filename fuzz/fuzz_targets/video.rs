#![no_main]

use libfuzzer_sys::fuzz_target;
use tiller_client::LONGEST_SIDE;
use tiller_link::{LinkError, Video};

const A_GOOD_FILM: &[u8] = include_bytes!("../seeds/video/small");
const HEAD_OF_A_BOX: usize = 8;

fn pieces_of(film: &[u8]) -> Vec<&[u8]> {
    let mut pieces = Vec::new();
    let mut begins = 0;
    let mut at = 0;

    while let Some((length, rest)) = film[at..].split_first_chunk::<4>() {
        let length = u32::from_be_bytes(*length) as usize;

        if length < HEAD_OF_A_BOX || length > film.len() - at {
            break;
        }

        at += length;

        if matches!(rest.get(..4), Some(b"moov" | b"mdat")) {
            pieces.push(&film[begins..at]);
            begins = at;
        }
    }

    if begins < film.len() {
        pieces.push(&film[begins..]);
    }

    pieces
}

fn take(video: &mut Video, piece: &[u8]) -> Result<bool, LinkError> {
    video.take(piece)?;

    let Some((frame, _)) = video.take_newest() else {
        return Ok(false);
    };
    let longest = LONGEST_SIDE as usize;
    let (width, height) = (frame.width, frame.height);

    assert!(width <= longest && height <= longest, "{width}x{height}");
    assert_eq!(frame.y.len(), width * height);
    assert_eq!(frame.u.len(), (width / 2) * (height / 2));
    assert_eq!(frame.v.len(), frame.u.len());

    video.recycle(frame);
    Ok(true)
}

fn play_as_sent(film: &[u8]) {
    let mut video = Video::default();

    for piece in pieces_of(film) {
        if take(&mut video, piece).is_err() {
            return;
        }
    }
}

fn play_between_a_good_head_and_a_good_picture(film: &[u8]) {
    let good = pieces_of(A_GOOD_FILM);
    let mut video = Video::default();

    take(&mut video, good[0]).expect("a good head");

    let fragments = pieces_of(film)
        .into_iter()
        .filter(|piece| !piece.windows(4).any(|kind| kind == b"moov"));

    for piece in fragments {
        if take(&mut video, piece).is_err() {
            return;
        }
    }

    let is_shown = take(&mut video, good[1]).expect("the next whole picture recovers");

    assert!(is_shown);
}

fuzz_target!(|film: &[u8]| {
    play_as_sent(film);
    play_between_a_good_head_and_a_good_picture(film);
});
