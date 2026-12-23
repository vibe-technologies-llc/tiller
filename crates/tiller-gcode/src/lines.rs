use std::{
    borrow::Cow,
    io::{self, BufRead, BufReader, Read, Seek, SeekFrom},
};

pub const LONGEST_LINE: usize = 64 * 1024;

const BUFFER: usize = 64 * 1024;

pub struct Line<'a> {
    pub offset: u64,
    pub length: u64,
    pub raw: &'a [u8],
    pub text: &'a [u8],
    pub begins: bool,
    pub ends: bool,
}

impl<'a> Line<'a> {
    pub fn has_a_newline(&self) -> bool {
        self.raw.ends_with(b"\n")
    }

    pub fn content(&self) -> Option<Content<'a>> {
        let text = self.text.trim_ascii_start();

        match text.first() {
            Some(_) if !self.begins => None,
            Some(b';') => Some(Content::Comment(String::from_utf8_lossy(text))),
            Some(_) => Some(Content::Code(text)),
            None => None,
        }
    }
}

pub enum Content<'a> {
    Comment(Cow<'a, str>),
    Code(&'a [u8]),
}

#[derive(Debug)]
pub struct Lines<R> {
    reader: BufReader<R>,
    size: u64,
    position: u64,
    bytes_read: u64,
    inside_a_line: bool,
    buffer: Vec<u8>,
}

impl<R: Read + Seek> Lines<R> {
    pub fn open(mut gcode: R) -> io::Result<Self> {
        let size = gcode.seek(SeekFrom::End(0))?;

        gcode.rewind()?;

        Ok(Self {
            reader: BufReader::with_capacity(BUFFER, gcode),
            size,
            position: 0,
            bytes_read: 0,
            inside_a_line: false,
            buffer: Vec::new(),
        })
    }

    pub fn size(&self) -> u64 {
        self.size
    }

    pub fn position(&self) -> u64 {
        self.position
    }

    pub fn bytes_read(&self) -> u64 {
        self.bytes_read + self.reader.buffer().len() as u64
    }

    pub fn seek_to_line_after(&mut self, offset: u64) -> io::Result<()> {
        let byte_before = offset.saturating_sub(1);

        self.bytes_read = self.bytes_read();
        self.position = self.reader.seek(SeekFrom::Start(byte_before))?;
        self.inside_a_line = offset > 0;

        Ok(())
    }

    pub fn next(&mut self) -> io::Result<Option<Line<'_>>> {
        let begins = !self.inside_a_line;
        let offset = self.position;
        let left = self.size.saturating_sub(offset);
        let allowed = left.min(LONGEST_LINE as u64);

        self.buffer.clear();

        let length = self
            .reader
            .by_ref()
            .take(allowed)
            .read_until(b'\n', &mut self.buffer)? as u64;

        if length == 0 {
            return Ok(None);
        }

        let newline = self.buffer.last() == Some(&b'\n');
        let ends = newline || length == left;
        let text = self.buffer.strip_suffix(b"\n").unwrap_or(&self.buffer);

        self.position += length;
        self.bytes_read += length;
        self.inside_a_line = !ends;

        Ok(Some(Line {
            offset,
            length,
            raw: &self.buffer,
            text: text.strip_suffix(b"\r").unwrap_or(text),
            begins,
            ends,
        }))
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    fn collect(lines: &mut Lines<Cursor<Vec<u8>>>) -> Vec<(u64, usize, bool, bool)> {
        let mut seen = Vec::new();

        while let Some(line) = lines.next().unwrap() {
            seen.push((line.offset, line.text.len(), line.begins, line.ends));
        }

        seen
    }

    #[test]
    fn lines_lose_their_endings_and_keep_their_offsets() {
        let mut lines = Lines::open(Cursor::new(b"G28\r\n\nM84".to_vec())).unwrap();

        assert_eq!(
            collect(&mut lines),
            [(0, 3, true, true), (5, 0, true, true), (6, 3, true, true)]
        );
    }

    #[test]
    fn a_line_without_end_arrives_in_capped_pieces() {
        let mut lines = Lines::open(Cursor::new(vec![b'x'; LONGEST_LINE + 10])).unwrap();

        assert_eq!(
            collect(&mut lines),
            [
                (0, LONGEST_LINE, true, false),
                (LONGEST_LINE as u64, 10, false, true)
            ]
        );
    }

    #[test]
    fn seeking_into_a_line_says_so_and_seeking_to_its_start_does_not_lose_it() {
        let mut lines = Lines::open(Cursor::new(b"one\ntwo\nthree\n".to_vec())).unwrap();

        lines.seek_to_line_after(5).unwrap();

        let inside = collect(&mut lines);

        lines.seek_to_line_after(4).unwrap();

        let at_start = collect(&mut lines);

        assert_eq!(inside, [(4, 3, false, true), (8, 5, true, true)]);
        assert_eq!(
            at_start,
            [(3, 0, false, true), (4, 3, true, true), (8, 5, true, true)]
        );
    }
}
