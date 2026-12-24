use rusty_h264_common::{
    NalUnitType,
    nal::{emulation_unprevent, split_annex_b},
};
use rusty_h264_decoder::Sps;
use tiller_client::LONGEST_SIDE;

use crate::LinkError;

const SIDE_OF_A_BLOCK: usize = 16;
const MOST_REFERENCE_PICTURES: u32 = 16;
const MOST_PICTURES_AT_ONCE: usize = 2;
const BEGINS_AT_THE_FIRST_BLOCK: u8 = 0x80;

pub fn pictures_begun_within_bounds(written: &[u8]) -> Result<usize, LinkError> {
    let mut begun = 0;

    for unit in split_annex_b(written) {
        let Some((header, rest)) = unit.split_first() else {
            continue;
        };

        match NalUnitType::from_id(*header) {
            NalUnitType::Sps => refuse_too_much(rest)?,

            NalUnitType::IdrSlice | NalUnitType::NonIdrSlice => {
                let is_the_first = rest
                    .first()
                    .is_some_and(|byte| byte & BEGINS_AT_THE_FIRST_BLOCK != 0);

                begun += usize::from(is_the_first);
            }

            _ => {}
        }
    }

    if begun > MOST_PICTURES_AT_ONCE {
        return Err(LinkError::CrowdedVideo);
    }

    Ok(begun)
}

fn refuse_too_much(set: &[u8]) -> Result<(), LinkError> {
    let Ok(set) = Sps::parse(&emulation_unprevent(set)) else {
        return Ok(());
    };
    let longest = usize::try_from(LONGEST_SIDE).unwrap_or(usize::MAX);

    let is_too_large = [set.pic_width_in_mbs, set.pic_height_in_mbs]
        .into_iter()
        .any(|blocks| blocks.saturating_mul(SIDE_OF_A_BLOCK) > longest);

    if is_too_large || set.max_num_ref_frames > MOST_REFERENCE_PICTURES {
        return Err(LinkError::VideoTooLarge);
    }

    Ok(())
}
