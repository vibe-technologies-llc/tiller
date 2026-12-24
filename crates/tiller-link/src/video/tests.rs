use std::mem;

use rusty_h264_common::{
    BitWriter,
    nal::{NalUnit, NalUnitType},
};

use super::*;

const BASELINE: u32 = 66;
const HEAD_OF_A_BOX: usize = 8;
const TWO_KEYFRAMES: &[u8] = include_bytes!("test_films/two_keyframes.mp4");
const LEAVES_THE_PICTURE_UNFINISHED: (usize, u8) = (179, 0x10);

fn pieces() -> Vec<Vec<u8>> {
    let mut pieces = Vec::new();
    let mut piece = Vec::new();
    let mut rest = TWO_KEYFRAMES;

    while let Some((length, _)) = rest.split_first_chunk::<4>() {
        let (one, after) = rest.split_at(u32::from_be_bytes(*length) as usize);

        piece.extend_from_slice(one);
        rest = after;

        if matches!(&one[4..HEAD_OF_A_BOX], b"moov" | b"mdat") {
            pieces.push(mem::take(&mut piece));
        }
    }

    pieces
}

fn shows_a_picture(video: &mut Video, piece: &[u8]) -> bool {
    video.take(piece).unwrap();
    video.take_newest().is_some()
}

fn sequence_of(blocks_across: u32, blocks_down: u32, reference_pictures: u32) -> Vec<u8> {
    let mut written = BitWriter::new();

    written.write_bits(BASELINE, 8);
    written.write_bits(0, 8);
    written.write_bits(40, 8);
    written.write_ue(0);
    written.write_ue(0);
    written.write_ue(2);
    written.write_ue(reference_pictures);
    written.write_bit(false);
    written.write_ue(blocks_across - 1);
    written.write_ue(blocks_down - 1);
    written.write_bit(true);
    written.write_bit(true);
    written.write_bit(false);
    written.write_bit(false);
    written.rbsp_trailing_bits();

    NalUnit::new(3, NalUnitType::Sps, written.finish().to_vec()).to_annex_b()
}

fn a_slice() -> Vec<u8> {
    NalUnit::new(3, NalUnitType::IdrSlice, vec![0x88, 0x80]).to_annex_b()
}

#[test]
fn a_piece_that_leaves_a_picture_unfinished_does_not_cost_the_next_keyframe() {
    let pieces = pieces();
    let mut video = Video::default();
    let mut spoiled = pieces[2].clone();
    let (at, flipped) = LEAVES_THE_PICTURE_UNFINISHED;

    spoiled[at] ^= flipped;

    assert!(!shows_a_picture(&mut video, &pieces[0]));
    assert!(shows_a_picture(&mut video, &pieces[1]));
    assert!(!shows_a_picture(&mut video, &spoiled));
    assert!(shows_a_picture(&mut video, &pieces[3]));
}

#[test]
fn a_size_no_app_shows_is_refused_before_the_decoder_hears_of_it() {
    let outcome = |written: &[u8]| pictures_begun_within_bounds(written);

    assert!(matches!(outcome(&sequence_of(128, 128, 16)), Ok(0)));

    for too_much in [
        sequence_of(129, 1, 1),
        sequence_of(1, 129, 1),
        sequence_of(1, 1, 17),
    ] {
        assert!(matches!(outcome(&too_much), Err(LinkError::VideoTooLarge)));
    }
}

#[test]
fn a_piece_holds_a_picture_or_the_two_halves_of_one_and_no_more() {
    let pictures = |count| a_slice().repeat(count);

    assert!(matches!(pictures_begun_within_bounds(&pictures(2)), Ok(2)));
    assert!(matches!(
        pictures_begun_within_bounds(&pictures(3)),
        Err(LinkError::CrowdedVideo)
    ));
}
