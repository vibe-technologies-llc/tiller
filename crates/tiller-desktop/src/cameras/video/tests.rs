use tiller_link::LinkError;

use super::*;
use crate::cameras::test_pictures::{FIVE_RED_THEN_FIVE_BLUE, SIZE, as_tillerd_sends_it};

const RED: [u8; 4] = [0, 0, 255, 255];
const BLUE: [u8; 4] = [255, 0, 0, 255];
const HEAD_OF_A_BOX: usize = 8;

fn colour_after(video: &mut Video, pieces: &[Vec<u8>]) -> Option<[u8; 4]> {
    for piece in pieces {
        video.take(piece).unwrap();
    }

    let mut size = None;

    let pixels = video.develop(|as_sent| {
        size = Some(as_sent);
        1
    })?;
    let image = pixels.into_image().unwrap();

    assert_eq!(size, Some(SIZE));

    image.as_bytes(0).unwrap().first_chunk().copied()
}

fn is_nearly(colour: Option<[u8; 4]>, wanted: [u8; 4]) -> bool {
    colour.is_some_and(|colour| {
        colour
            .iter()
            .zip(wanted)
            .all(|(one, other)| one.abs_diff(other) <= 4)
    })
}

fn pieces() -> Vec<Vec<u8>> {
    as_tillerd_sends_it(FIVE_RED_THEN_FIVE_BLUE)
}

#[test]
fn a_video_is_developed_in_its_colours_and_only_the_newest_picture_of_it() {
    let pieces = pieces();
    let mut video = Video::default();

    assert_eq!(pieces.len(), 11);
    assert_eq!(colour_after(&mut video, &pieces[..1]), None);
    assert!(is_nearly(colour_after(&mut video, &pieces[1..3]), RED));
    assert_eq!(colour_after(&mut video, &[]), None);
    assert!(is_nearly(colour_after(&mut video, &pieces[3..]), BLUE));
}

#[test]
fn a_new_head_begins_another_video() {
    let pieces = pieces();
    let mut video = Video::default();

    assert!(is_nearly(colour_after(&mut video, &pieces), BLUE));
    assert!(is_nearly(colour_after(&mut video, &pieces[..2]), RED));
}

#[test]
fn a_piece_that_was_spoiled_costs_the_pictures_up_to_the_next_whole_one() {
    let mut pieces = pieces();
    let mut video = Video::default();
    let slice = pieces[1].len() - 4;

    pieces[1][slice..].fill(0xff);

    let place_of_the_kind = pieces[1]
        .windows(4)
        .position(|kind| kind == b"mdat")
        .unwrap()
        + HEAD_OF_A_BOX;

    pieces[1][place_of_the_kind] = 0x41;

    let _what_is_left_of_it_may_be_seen = colour_after(&mut video, &pieces[..5]);

    assert!(is_nearly(colour_after(&mut video, &pieces[5..]), BLUE));
}

#[test]
fn what_no_decoder_here_knows_is_told_as_such() {
    let mut pieces = pieces();

    let place = pieces[0]
        .windows(4)
        .position(|kind| kind == b"avcC")
        .unwrap();

    pieces[0][place..place + 4].copy_from_slice(b"hvcC");

    let refused = Video::default().take(&pieces[0]).unwrap_err();

    assert!(matches!(
        refused,
        PictureTrouble::UnknownVideo(LinkError::UnreadableVideoHead)
    ));
}

#[test]
fn nothing_that_was_changed_on_the_way_stops_the_app() {
    let pieces = pieces();

    for seed in 0..400_usize {
        let mut video = Video::default();

        for (number, piece) in pieces.iter().enumerate() {
            let mut piece = piece.clone();

            let place = (seed * 7919 + number * 104_729) % piece.len();

            piece[place] ^= u8::try_from(seed % 255).unwrap() + 1;

            if video.take(&piece).is_err() {
                break;
            }

            let _it_may_show_anything = video.develop(|_| 2);
        }
    }
}
