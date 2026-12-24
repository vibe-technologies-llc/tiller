use rusty_h264_common::nal::emulation_unprevent;

use super::ColourTags;

const PROFILES_WITH_MORE_TO_SAY: [u32; 13] =
    [100, 110, 122, 244, 44, 83, 86, 118, 128, 138, 139, 134, 135];
const A_RATIO_OF_ITS_OWN: u32 = 255;
const THREE_PLANES: u32 = 3;
const LONGEST_NUMBER: u32 = 31;

struct Bits<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Bits<'_> {
    fn bit(&mut self) -> Option<bool> {
        let byte = self.bytes.get(self.at / 8)?;
        let bit = byte >> (7 - self.at % 8) & 1;

        self.at += 1;
        Some(bit == 1)
    }

    fn bits(&mut self, count: u32) -> Option<u32> {
        (0..count).try_fold(0, |read, _| Some(read << 1 | u32::from(self.bit()?)))
    }

    fn number(&mut self) -> Option<u32> {
        let mut zeros = 0;

        while !self.bit()? {
            zeros += 1;

            if zeros > LONGEST_NUMBER {
                return None;
            }
        }

        Some((1 << zeros) - 1 + self.bits(zeros)?)
    }

    fn signed(&mut self) -> Option<i32> {
        let number = i32::try_from(self.number()?).ok()?;

        Some(if number % 2 == 0 {
            -(number / 2)
        } else {
            number / 2 + 1
        })
    }
}

pub fn colours_in(sequence: &[u8]) -> ColourTags {
    let bytes = emulation_unprevent(sequence.get(1..).unwrap_or_default());

    read_the_colours(&mut Bits {
        bytes: &bytes,
        at: 0,
    })
    .unwrap_or_default()
}

fn read_the_colours(bits: &mut Bits<'_>) -> Option<ColourTags> {
    let profile = bits.bits(8)?;

    bits.bits(16)?;
    bits.number()?;

    if PROFILES_WITH_MORE_TO_SAY.contains(&profile) {
        pass_over_the_samples(bits)?;
    }

    bits.number()?;
    pass_over_the_order(bits)?;
    bits.number()?;
    bits.bit()?;
    bits.number()?;
    bits.number()?;

    if !bits.bit()? {
        bits.bit()?;
    }

    bits.bit()?;

    if bits.bit()? {
        for _ in 0..4 {
            bits.number()?;
        }
    }

    if !bits.bit()? {
        return None;
    }

    if bits.bit()? && bits.bits(8)? == A_RATIO_OF_ITS_OWN {
        bits.bits(32)?;
    }

    if bits.bit()? {
        bits.bit()?;
    }

    if !bits.bit()? {
        return None;
    }

    bits.bits(3)?;

    let is_full_range = bits.bit()?;
    let matrix = if bits.bit()? {
        bits.bits(16)?;
        u16::try_from(bits.bits(8)?).ok()?
    } else {
        ColourTags::default().matrix
    };

    Some(ColourTags {
        matrix,
        is_full_range,
    })
}

fn pass_over_the_samples(bits: &mut Bits<'_>) -> Option<()> {
    let format = bits.number()?;

    if format == THREE_PLANES {
        bits.bit()?;
    }

    bits.number()?;
    bits.number()?;
    bits.bit()?;

    if bits.bit()? {
        let lists = if format == THREE_PLANES { 12 } else { 8 };

        for list in 0..lists {
            if bits.bit()? {
                pass_over_a_scale(bits, if list < 6 { 16 } else { 64 })?;
            }
        }
    }

    Some(())
}

fn pass_over_a_scale(bits: &mut Bits<'_>, length: usize) -> Option<()> {
    let (mut last, mut next) = (8_i32, 8_i32);

    for _ in 0..length {
        if next != 0 {
            next = last.checked_add(bits.signed()?)?.rem_euclid(256);
        }

        if next != 0 {
            last = next;
        }
    }

    Some(())
}

fn pass_over_the_order(bits: &mut Bits<'_>) -> Option<()> {
    match bits.number()? {
        0 => {
            bits.number()?;
        }

        1 => {
            bits.bit()?;
            bits.signed()?;
            bits.signed()?;

            for _ in 0..bits.number()?.min(255) {
                bits.signed()?;
            }
        }

        _ => {}
    }

    Some(())
}

#[cfg(test)]
mod tests {
    use rusty_h264_common::BitWriter;

    use super::*;

    fn sequence(profile: u32, colours: Option<(bool, Option<u32>)>) -> Vec<u8> {
        let mut written = BitWriter::new();

        written.write_bits(0x67, 8);
        written.write_bits(profile, 8);
        written.write_bits(31, 16);
        written.write_ue(0);

        if profile == 100 {
            written.write_ue(1);
            written.write_ue(0);
            written.write_ue(0);
            written.write_bit(false);
            written.write_bit(true);
            written.write_bit(true);
            written.write_ue(16);

            for _ in 1..8 {
                written.write_bit(false);
            }
        }

        written.write_ue(0);
        written.write_ue(0);
        written.write_ue(4);
        written.write_ue(1);
        written.write_bit(false);
        written.write_ue(79);
        written.write_ue(44);
        written.write_bit(true);
        written.write_bit(true);
        written.write_bit(false);
        written.write_bit(colours.is_some());

        if let Some((is_full, matrix)) = colours {
            written.write_bit(true);
            written.write_bits(1, 8);
            written.write_bit(false);
            written.write_bit(true);
            written.write_bits(5, 3);
            written.write_bit(is_full);
            written.write_bit(matrix.is_some());

            if let Some(matrix) = matrix {
                written.write_bits(0x0101, 16);
                written.write_bits(matrix, 8);
            }
        }

        written.rbsp_trailing_bits();
        written.finish().to_vec()
    }

    #[test]
    fn the_colours_a_sequence_tells_are_read_and_else_the_usual_ones_taken() {
        for profile in [66, 100] {
            assert_eq!(colours_in(&sequence(profile, None)), ColourTags::default());
            assert_eq!(
                colours_in(&sequence(profile, Some((true, Some(6))))),
                ColourTags {
                    matrix: 6,
                    is_full_range: true
                }
            );
            assert_eq!(
                colours_in(&sequence(profile, Some((true, None)))),
                ColourTags {
                    is_full_range: true,
                    ..ColourTags::default()
                }
            );
        }

        assert_eq!(colours_in(&[]), ColourTags::default());
        assert_eq!(colours_in(&[0x67; 9]), ColourTags::default());
    }
}
