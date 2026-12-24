const START_OF_A_UNIT: &[u8] = &[0, 0, 0, 1];
const HEAD: usize = 8;
const LONG_HEAD: usize = 16;
const BEFORE_THE_ENTRIES: usize = 8;
const BEFORE_THE_BOXES_OF_AN_ENTRY: usize = 78;
const WAY_TO_THE_ENTRIES: [&[u8; 4]; 6] = [b"moov", b"trak", b"mdia", b"minf", b"stbl", b"stsd"];
const FULL_RANGE: u8 = 0x80;
const COUNT_OF_SEQUENCES: u8 = 0x1f;
const BT709: u16 = 1;

pub const KIND_OF_A_UNIT: u8 = 0x1f;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColourTags {
    pub matrix: u16,
    pub is_full_range: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Head {
    parameters: Vec<u8>,
    bytes_of_a_length: usize,
    pub colours: ColourTags,
}

struct Boxes<'a>(&'a [u8]);

impl Default for ColourTags {
    fn default() -> Self {
        Self {
            matrix: BT709,
            is_full_range: false,
        }
    }
}

impl<'a> Iterator for Boxes<'a> {
    type Item = (&'a [u8], &'a [u8]);

    fn next(&mut self) -> Option<Self::Item> {
        let (short, rest) = self.0.split_first_chunk::<4>()?;
        let kind = rest.get(..4)?;

        let (head, length) = match u32::from_be_bytes(*short) {
            0 => (HEAD, self.0.len()),

            1 => {
                let long = self.0.get(HEAD..LONG_HEAD)?.first_chunk::<8>()?;

                (LONG_HEAD, usize::try_from(u64::from_be_bytes(*long)).ok()?)
            }

            length => (HEAD, usize::try_from(length).ok()?),
        };

        let inside = self.0.get(head..length)?;

        self.0 = &self.0[length..];
        Some((kind, inside))
    }
}

impl Head {
    pub fn is_in(piece: &[u8]) -> bool {
        inside(piece, *b"moov").is_some()
    }

    pub fn read(piece: &[u8]) -> Option<Self> {
        let entries = WAY_TO_THE_ENTRIES
            .iter()
            .try_fold(piece, |within, kind| inside(within, **kind))?;

        let entry = Boxes(entries.get(BEFORE_THE_ENTRIES..)?).find_map(|(_, entry)| {
            entry
                .get(BEFORE_THE_BOXES_OF_AN_ENTRY..)
                .filter(|boxes| inside(boxes, *b"avcC").is_some())
        })?;
        let (parameters, bytes_of_a_length) = read_the_configuration(inside(entry, *b"avcC")?)?;

        Some(Self {
            parameters,
            bytes_of_a_length,
            colours: inside(entry, *b"colr")
                .and_then(read_the_colours)
                .unwrap_or_default(),
        })
    }

    pub fn of(parameters: Vec<u8>, colours: ColourTags) -> Self {
        Self {
            parameters,
            bytes_of_a_length: 0,
            colours,
        }
    }

    pub fn parameters(&self) -> &[u8] {
        &self.parameters
    }

    pub fn units<'a>(&self, picture: &'a [u8]) -> impl Iterator<Item = &'a [u8]> + use<'a> {
        let bytes_of_a_length = self.bytes_of_a_length;
        let mut rest = picture;

        std::iter::from_fn(move || {
            let (length, after) = rest.split_at_checked(bytes_of_a_length)?;
            let length = length
                .iter()
                .fold(0, |length, byte| length << 8 | usize::from(*byte));

            let (unit, after) = after.split_at_checked(length)?;

            rest = after;
            Some(unit)
        })
        .filter(|unit| !unit.is_empty())
    }
}

pub fn pictures_in(piece: &[u8]) -> impl Iterator<Item = &[u8]> {
    Boxes(piece)
        .filter(|(kind, _)| kind == b"mdat")
        .map(|(_, inside)| inside)
}

pub fn write_a_unit(unit: &[u8], into: &mut Vec<u8>) {
    into.extend_from_slice(START_OF_A_UNIT);
    into.extend_from_slice(unit);
}

fn inside(within: &[u8], wanted: [u8; 4]) -> Option<&[u8]> {
    Boxes(within)
        .find(|(kind, _)| **kind == wanted)
        .map(|(_, inside)| inside)
}

fn read_the_configuration(written: &[u8]) -> Option<(Vec<u8>, usize)> {
    let (head, mut rest) = written.split_first_chunk::<5>()?;
    let mut parameters = Vec::new();

    for counted_by in [COUNT_OF_SEQUENCES, u8::MAX] {
        let (count, after) = rest.split_first()?;

        rest = after;

        for _ in 0..count & counted_by {
            let (length, after) = rest.split_first_chunk::<2>()?;

            let (unit, after) = after.split_at_checked(usize::from(u16::from_be_bytes(*length)))?;

            write_a_unit(unit, &mut parameters);
            rest = after;
        }
    }

    Some((parameters, usize::from(head[4] & 3) + 1))
}

fn read_the_colours(written: &[u8]) -> Option<ColourTags> {
    let numbers = written.strip_prefix(b"nclx")?;
    let [_, _, _, _, high, low, range, ..] = *numbers else {
        return None;
    };

    Some(ColourTags {
        matrix: u16::from_be_bytes([high, low]),
        is_full_range: range & FULL_RANGE != 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONFIGURATION: &[u8] = &[
        1, 100, 0, 31, 0xff, 0xe1, 0, 2, 0x67, 0x64, 1, 0, 1, 0x68, 0xfd,
    ];

    fn boxed(kind: [u8; 4], inside: &[u8]) -> Vec<u8> {
        let length = u32::try_from(HEAD + inside.len()).unwrap();

        [&length.to_be_bytes(), &kind[..], inside].concat()
    }

    fn head(boxes: &[Vec<u8>]) -> Vec<u8> {
        let entry = boxed(
            *b"avc1",
            &[vec![0; BEFORE_THE_BOXES_OF_AN_ENTRY], boxes.concat()].concat(),
        );
        let entries = boxed(*b"stsd", &[vec![0; BEFORE_THE_ENTRIES], entry].concat());

        let movie = WAY_TO_THE_ENTRIES[..5]
            .iter()
            .rev()
            .fold(entries, |inside, kind| boxed(**kind, &inside));

        [boxed(*b"ftyp", b"iso5"), movie].concat()
    }

    #[test]
    fn the_head_gives_what_a_decoder_starts_with_and_the_colours() {
        let plain = head(&[boxed(*b"avcC", CONFIGURATION)]);
        let full = head(&[
            boxed(*b"avcC", CONFIGURATION),
            boxed(*b"colr", b"nclx\0\x05\0\x05\0\x06\x80"),
        ]);

        let read = Head::read(&plain).unwrap();

        assert!(Head::is_in(&plain));
        assert_eq!(
            read.parameters(),
            [0, 0, 0, 1, 0x67, 0x64, 0, 0, 0, 1, 0x68]
        );
        assert_eq!(read.colours, ColourTags::default());
        assert_eq!(
            Head::read(&full).unwrap().colours,
            ColourTags {
                matrix: 6,
                is_full_range: true
            }
        );
    }

    #[test]
    fn a_picture_is_taken_apart_into_its_units() {
        let head = Head::read(&head(&[boxed(*b"avcC", CONFIGURATION)])).unwrap();
        let piece = [
            boxed(*b"moof", b"1"),
            boxed(*b"mdat", &[0, 0, 0, 2, 6, 5, 0, 0, 0, 0, 0, 0, 0, 1, 0x65]),
        ]
        .concat();

        let picture = pictures_in(&piece).next().unwrap();

        assert_eq!(
            head.units(picture).collect::<Vec<_>>(),
            [&[6, 5][..], &[0x65]]
        );
    }

    #[test]
    fn what_was_cut_off_or_lies_about_its_length_gives_nothing_and_ends() {
        let whole = head(&[boxed(*b"avcC", CONFIGURATION)]);

        for end in 0..whole.len() {
            assert_eq!(Head::read(&whole[..end]), None, "{end}");
        }

        for lying in [
            &[0, 0, 0, 4, b'm', b'd', b'a', b't'][..],
            &[0, 0, 0, 200, b'm', b'd', b'a', b't'],
            &[
                0, 0, 0, 1, b'm', b'd', b'a', b't', 255, 255, 255, 255, 255, 255, 255, 255,
            ],
        ] {
            assert_eq!(pictures_in(lying).count(), 0, "{lying:?}");
        }

        let head = Head::read(&whole).unwrap();

        assert_eq!(head.units(&[255, 255, 255, 255, 1]).count(), 0);
    }
}
