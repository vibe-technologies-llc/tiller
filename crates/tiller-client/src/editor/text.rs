use std::{borrow::Cow, ops::Range, sync::Arc};

use memchr::{memchr, memchr_iter, memrchr};

const LEAF: usize = 32 * 1024;
const LARGEST_LEAF: usize = 2 * LEAF;
const LINE_BREAK: u8 = b'\n';
const BEFORE_THE_BREAK: u8 = b'\r';

#[derive(Clone, Debug)]
struct Leaf {
    bytes: Arc<Vec<u8>>,
    length: u32,
    breaks: u32,
}

#[derive(Clone, Debug, Default)]
pub struct Text {
    leaves: Vec<Leaf>,
    length: usize,
    breaks: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spot {
    leaf: usize,
    within: usize,
}

impl Leaf {
    #[allow(clippy::cast_possible_truncation)]
    fn of(bytes: Vec<u8>) -> Self {
        Self {
            length: bytes.len() as u32,
            breaks: breaks_in(&bytes) as u32,
            bytes: Arc::new(bytes),
        }
    }

    fn len(&self) -> usize {
        self.length as usize
    }

    fn breaks(&self) -> usize {
        self.breaks as usize
    }
}

impl From<&[u8]> for Text {
    fn from(bytes: &[u8]) -> Self {
        let mut text = Self::default();

        text.push(bytes);
        text
    }
}

impl PartialEq for Text {
    fn eq(&self, other: &Self) -> bool {
        if self.length != other.length || self.breaks != other.breaks {
            return false;
        }

        let mut at = 0;

        self.pieces(0..self.length).all(|piece| {
            let range = at..at + piece.len();

            at = range.end;
            *piece == *other.read(range)
        })
    }
}

impl Eq for Text {}

impl Text {
    pub fn len(&self) -> usize {
        self.length
    }

    pub fn is_empty(&self) -> bool {
        self.length == 0
    }

    pub fn lines(&self) -> usize {
        self.breaks + 1
    }

    pub(super) fn push(&mut self, bytes: &[u8]) {
        let begun = self
            .leaves
            .pop_if(|leaf| leaf.len() < LEAF)
            .map_or_else(Vec::new, |leaf| {
                self.length -= leaf.len();
                self.breaks -= leaf.breaks();

                Arc::try_unwrap(leaf.bytes).unwrap_or_else(|shared| shared.to_vec())
            });
        let (completing, rest) = bytes.split_at(bytes.len().min(LEAF - begun.len()));

        self.append([begun.as_slice(), completing].concat());

        for piece in rest.chunks(LEAF) {
            self.append(piece.to_vec());
        }
    }

    pub(super) fn followed_by(mut self, other: &Self) -> Self {
        self.replace(self.length..self.length, other);
        self
    }

    pub fn pieces(&self, range: Range<usize>) -> impl Iterator<Item = &[u8]> {
        let range = self.within(range);
        let first = self.spot(range.start);
        let mut left = range.len();
        let mut from = first.within;

        self.leaves[first.leaf..].iter().map_while(move |leaf| {
            if left == 0 {
                return None;
            }

            let piece = &leaf.bytes[from..leaf.len().min(from + left)];

            from = 0;
            left -= piece.len();
            Some(piece)
        })
    }

    pub(super) fn characters_in(&self, range: Range<usize>) -> usize {
        self.pieces(range)
            .flatten()
            .filter(|byte| !matches!(byte, 0x80..=0xBF))
            .count()
    }

    pub(super) fn read(&self, range: Range<usize>) -> Cow<'_, [u8]> {
        let range = self.within(range);
        let mut pieces = self.pieces(range.clone());

        let first = pieces.next().unwrap_or_default();

        if first.len() == range.len() {
            return Cow::Borrowed(first);
        }

        let mut read = Vec::with_capacity(range.len());

        read.extend_from_slice(first);
        pieces.for_each(|piece| read.extend_from_slice(piece));
        Cow::Owned(read)
    }

    pub(super) fn part(&self, range: Range<usize>) -> Self {
        let mut part = Self::default();
        let range = self.within(range);

        if range.is_empty() {
            return part;
        }

        let first = self.spot(range.start);
        let mut from = first.within;
        let mut left = range.len();

        for leaf in &self.leaves[first.leaf..] {
            if left == 0 {
                break;
            }

            let until = leaf.len().min(from + left);

            left -= until - from;

            if from == 0 && until == leaf.len() {
                part.count(leaf);
                part.leaves.push(leaf.clone());
            } else {
                part.append(leaf.bytes[from..until].to_vec());
            }

            from = 0;
        }

        part
    }

    pub(super) fn line_at(&self, offset: usize) -> usize {
        let spot = self.spot(offset.min(self.length));

        let above: usize = self.leaves[..spot.leaf].iter().map(Leaf::breaks).sum();
        let here = self
            .leaves
            .get(spot.leaf)
            .map_or(0, |leaf| breaks_in(&leaf.bytes[..spot.within]));

        above + here
    }

    pub(super) fn start_of_line(&self, line: usize) -> usize {
        let Some(mut wanted) = line.checked_sub(1) else {
            return 0;
        };
        let mut start = 0;

        for leaf in &self.leaves {
            if wanted < leaf.breaks() {
                let within = memchr_iter(LINE_BREAK, &leaf.bytes)
                    .nth(wanted)
                    .unwrap_or_default();

                return start + within + 1;
            }

            wanted -= leaf.breaks();
            start += leaf.len();
        }

        self.length
    }

    pub(super) fn start_of_the_line_with(&self, offset: usize) -> usize {
        let offset = offset.min(self.length);
        let spot = self.spot(offset);
        let mut end = spot.within;

        let mut start = offset - spot.within;

        for index in (0..=spot.leaf).rev() {
            let last_break = self
                .leaves
                .get(index)
                .and_then(|leaf| memrchr(LINE_BREAK, &leaf.bytes[..end]));

            if let Some(found) = last_break {
                return start + found + 1;
            }

            if let Some(before) = index.checked_sub(1) {
                end = self.leaves[before].len();
                start -= end;
            }
        }

        0
    }

    pub(super) fn break_after(&self, offset: usize) -> Option<usize> {
        let mut at = offset.min(self.length);

        for piece in self.pieces(at..self.length) {
            if let Some(found) = memchr(LINE_BREAK, piece) {
                return Some(at + found);
            }

            at += piece.len();
        }

        None
    }

    pub(super) fn end_of_the_line_with(&self, offset: usize) -> usize {
        let Some(line_break) = self.break_after(offset) else {
            return self.length;
        };

        let has_two_signs = line_break > 0
            && self.byte(line_break - 1) == Some(BEFORE_THE_BREAK)
            && line_break > self.start_of_the_line_with(offset);

        line_break - usize::from(has_two_signs)
    }

    pub(super) fn end_with_the_break(&self, offset: usize) -> usize {
        self.break_after(offset).map_or(self.length, |at| at + 1)
    }

    pub(super) fn byte(&self, offset: usize) -> Option<u8> {
        if offset >= self.length {
            return None;
        }

        let spot = self.spot(offset);

        self.leaves[spot.leaf].bytes.get(spot.within).copied()
    }

    pub(super) fn replace(&mut self, range: Range<usize>, by: &Self) -> Self {
        let range = self.within(range);
        let removed = self.part(range.clone());
        let first = self.spot(range.start);

        let stays_in_a_leaf = self.leaves.get(first.leaf).is_some_and(|leaf| {
            first.within + range.len() <= leaf.len()
                && leaf.len() - range.len() + by.length <= LARGEST_LEAF
                && leaf.len() > range.len()
        });

        if stays_in_a_leaf {
            self.replace_in_a_leaf(first, range.len(), by);
        } else {
            self.replace_leaves(first, &range, by);
        }

        self.length = self.length - removed.length + by.length;
        self.breaks = self.breaks - removed.breaks + by.breaks;
        removed
    }

    #[allow(clippy::cast_possible_truncation)]
    fn replace_in_a_leaf(&mut self, at: Spot, length: usize, by: &Self) {
        let leaf = &mut self.leaves[at.leaf];
        let gone = at.within..at.within + length;

        let breaks_gone = breaks_in(&leaf.bytes[gone.clone()]);
        let coming = by.read(0..by.length);

        Arc::make_mut(&mut leaf.bytes).splice(gone, coming.iter().copied());

        leaf.length = leaf.bytes.len() as u32;
        leaf.breaks = (leaf.breaks() - breaks_gone + by.breaks) as u32;
    }

    fn replace_leaves(&mut self, first: Spot, range: &Range<usize>, by: &Self) {
        let last = self.spot(range.end);
        let before = self
            .leaves
            .get(first.leaf)
            .map(|leaf| leaf.bytes[..first.within].to_vec());
        let after = self
            .leaves
            .get(last.leaf)
            .map(|leaf| leaf.bytes[last.within..].to_vec());

        let coming: Vec<_> = before
            .map(Leaf::of)
            .into_iter()
            .chain(by.leaves.iter().cloned())
            .chain(after.map(Leaf::of))
            .filter(|leaf| leaf.length > 0)
            .collect();
        let end = first.leaf + coming.len();
        let gone = first.leaf..self.leaves.len().min(last.leaf + 1);

        self.leaves.splice(gone, coming);

        for joint in [end, end.saturating_sub(1), first.leaf + 1, first.leaf] {
            self.join_with_the_one_before(joint);
        }
    }

    fn join_with_the_one_before(&mut self, index: usize) {
        let is_small = index > 0
            && self
                .leaves
                .get(index)
                .is_some_and(|leaf| leaf.len() + self.leaves[index - 1].len() <= LEAF);

        if is_small {
            let after = self.leaves.remove(index);
            let before = &mut self.leaves[index - 1];

            Arc::make_mut(&mut before.bytes).extend_from_slice(&after.bytes);
            before.length += after.length;
            before.breaks += after.breaks;
        }
    }

    fn append(&mut self, bytes: Vec<u8>) {
        if !bytes.is_empty() {
            let leaf = Leaf::of(bytes);

            self.count(&leaf);
            self.leaves.push(leaf);
        }
    }

    fn count(&mut self, leaf: &Leaf) {
        self.length += leaf.len();
        self.breaks += leaf.breaks();
    }

    fn within(&self, range: Range<usize>) -> Range<usize> {
        let end = range.end.min(self.length);

        range.start.min(end)..end
    }

    fn spot(&self, offset: usize) -> Spot {
        let mut within = offset;

        for (leaf, known) in self.leaves.iter().enumerate() {
            if within < known.len() {
                return Spot { leaf, within };
            }

            within -= known.len();
        }

        Spot {
            leaf: self.leaves.len(),
            within: 0,
        }
    }
}

fn breaks_in(bytes: &[u8]) -> usize {
    memchr_iter(LINE_BREAK, bytes).count()
}
