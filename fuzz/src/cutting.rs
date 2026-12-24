use std::io::{self, Read, Seek, SeekFrom};

const LARGEST_PIECE: usize = 64;

pub fn pieces(bytes: &[u8]) -> impl Iterator<Item = &[u8]> {
    bytes.chunks(piece_size(bytes))
}

pub fn on_two_sides<'t>(text: &'t str, separator: &str) -> (&'t str, &'t str) {
    text.split_once(separator).unwrap_or(("", text))
}

fn piece_size(bytes: &[u8]) -> usize {
    bytes
        .last()
        .map_or(1, |last| usize::from(*last) % LARGEST_PIECE + 1)
}

#[derive(Debug)]
pub struct Dripping<'a> {
    bytes: io::Cursor<&'a [u8]>,
    most: usize,
}

impl<'a> Dripping<'a> {
    pub fn of(bytes: &'a [u8]) -> Self {
        Self {
            bytes: io::Cursor::new(bytes),
            most: piece_size(bytes),
        }
    }
}

impl Read for Dripping<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let most = buffer.len().min(self.most);

        self.bytes.read(&mut buffer[..most])
    }
}

impl Seek for Dripping<'_> {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        self.bytes.seek(to)
    }
}
