use super::LineKind;

pub const MICRONS: f64 = 1000.0;

const PRINTS: u8 = 1;
const CLIMBS: u8 = 1 << 1;
const CHANGES_SPEED: u8 = 1 << 2;
const CHANGES_LOOK: u8 = 1 << 3;

pub type Spot = [i64; 3];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    pub from: [f64; 3],
    pub to: [f64; 3],
    pub prints: bool,
    pub kind: LineKind,
    pub tool: u8,
    pub speed: f64,
    pub ends_at: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look {
    pub kind: LineKind,
    pub tool: u8,
    pub millimetres_a_minute: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stand {
    pub at: Spot,
    pub offset: u64,
    pub look: Look,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RawStep {
    pub from: Spot,
    pub stand: Stand,
    pub prints: bool,
}

#[derive(Debug)]
pub struct Piece {
    begins: Stand,
    written: Box<[u8]>,
}

#[derive(Debug, Default)]
pub struct Pen {
    begins: Stand,
    now: Stand,
    written: Vec<u8>,
}

#[derive(Clone, Debug)]
pub struct RawSteps<'a> {
    now: Stand,
    left: &'a [u8],
}

#[derive(Clone, Debug)]
pub struct Steps<'a>(RawSteps<'a>);

impl Piece {
    pub fn steps(&self) -> Steps<'_> {
        Steps(self.raw_steps())
    }

    pub fn bytes(&self) -> usize {
        self.written.len() + size_of::<Self>()
    }

    pub fn begins_at(&self) -> u64 {
        self.begins.offset
    }

    pub(super) fn begins(&self) -> Stand {
        self.begins
    }

    pub(super) fn raw_steps(&self) -> RawSteps<'_> {
        RawSteps {
            now: self.begins,
            left: &self.written,
        }
    }
}

impl Pen {
    pub fn standing_at(begins: Stand) -> Self {
        Self {
            begins,
            now: begins,
            written: Vec::new(),
        }
    }

    pub fn stand(&self) -> Stand {
        self.now
    }

    pub fn length(&self) -> usize {
        self.written.len()
    }

    pub fn is_empty(&self) -> bool {
        self.written.is_empty()
    }

    pub fn step(&mut self, to: Stand, prints: bool) {
        let before = self.now;
        let [across, along, up] =
            std::array::from_fn(|axis| to.at[axis].wrapping_sub(before.at[axis]));

        let is_another_look = (to.look.kind, to.look.tool) != (before.look.kind, before.look.tool);
        let is_another_speed = to.look.millimetres_a_minute != before.look.millimetres_a_minute;

        let flag = |is_set: bool, flag: u8| if is_set { flag } else { 0 };

        self.written.push(
            flag(prints, PRINTS)
                | flag(up != 0, CLIMBS)
                | flag(is_another_speed, CHANGES_SPEED)
                | flag(is_another_look, CHANGES_LOOK),
        );
        self.signed(across);
        self.signed(along);

        if up != 0 {
            self.signed(up);
        }

        if is_another_speed {
            self.number(to.look.millimetres_a_minute.into());
        }

        if is_another_look {
            self.written.extend([to.look.kind as u8, to.look.tool]);
        }

        self.number(to.offset.wrapping_sub(before.offset));
        self.now = to;
    }

    pub fn lift(&mut self) -> Piece {
        let piece = Piece {
            begins: self.begins,
            written: self.written.as_slice().into(),
        };

        self.written.clear();
        self.begins = self.now;
        piece
    }

    pub fn go_to(&mut self, stand: Stand) {
        self.now = stand;

        if self.written.is_empty() {
            self.begins = stand;
        }
    }

    #[allow(clippy::cast_sign_loss)]
    fn signed(&mut self, number: i64) {
        self.number(((number << 1) ^ (number >> 63)) as u64);
    }

    #[allow(clippy::cast_possible_truncation)]
    fn number(&mut self, mut number: u64) {
        while number >= 0x80 {
            self.written.push(number as u8 | 0x80);
            number >>= 7;
        }

        self.written.push(number as u8);
    }
}

impl RawSteps<'_> {
    fn byte(&mut self) -> Option<u8> {
        let (first, left) = self.left.split_first()?;

        self.left = left;
        Some(*first)
    }

    fn number(&mut self) -> Option<u64> {
        let mut number = 0_u64;
        let mut shift = 0_u32;

        loop {
            let byte = self.byte()?;

            number |= u64::from(byte & 0x7f).checked_shl(shift)?;
            shift += 7;

            if byte < 0x80 {
                return Some(number);
            }
        }
    }

    #[allow(clippy::cast_possible_wrap)]
    fn signed(&mut self) -> Option<i64> {
        let number = self.number()?;

        Some((number >> 1) as i64 ^ -((number & 1) as i64))
    }
}

impl Iterator for RawSteps<'_> {
    type Item = RawStep;

    fn next(&mut self) -> Option<RawStep> {
        let flags = self.byte()?;
        let from = self.now.at;

        self.now.at[0] = from[0].wrapping_add(self.signed()?);
        self.now.at[1] = from[1].wrapping_add(self.signed()?);

        if flags & CLIMBS != 0 {
            self.now.at[2] = from[2].wrapping_add(self.signed()?);
        }

        if flags & CHANGES_SPEED != 0 {
            self.now.look.millimetres_a_minute = u32::try_from(self.number()?).ok()?;
        }

        if flags & CHANGES_LOOK != 0 {
            self.now.look.kind = LineKind::numbered(self.byte()?);
            self.now.look.tool = self.byte()?;
        }

        self.now.offset = self.now.offset.wrapping_add(self.number()?);

        Some(RawStep {
            from,
            stand: self.now,
            prints: flags & PRINTS != 0,
        })
    }
}

impl Iterator for Steps<'_> {
    type Item = Step;

    fn next(&mut self) -> Option<Step> {
        self.0.next().map(
            |RawStep {
                 from,
                 stand,
                 prints,
             }| Step {
                from: in_millimetres(from),
                to: in_millimetres(stand.at),
                prints,
                kind: stand.look.kind,
                tool: stand.look.tool,
                speed: f64::from(stand.look.millimetres_a_minute) / 60.0,
                ends_at: stand.offset,
            },
        )
    }
}

#[allow(clippy::cast_precision_loss)]
pub fn in_millimetres(spot: Spot) -> [f64; 3] {
    spot.map(|microns| microns as f64 / MICRONS)
}

#[allow(clippy::cast_possible_truncation)]
pub fn in_microns(millimetres: f64) -> i64 {
    (millimetres * MICRONS).round() as i64
}
