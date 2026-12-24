use std::time::Duration;

use crate::FilePath;

const BYTES_READ_AT_ONCE: u64 = 1024;
const MOST_READS: u8 = 6;
const SHORT_HEAD: u64 = 8;
const LONG_HEAD: u64 = 16;
const SIZE_FOLLOWS: u64 = 1;

const FILM: &[u8; 4] = b"moov";
const FILM_HEAD: &[u8; 4] = b"mvhd";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FilmPart {
    pub from: u64,
    pub length: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilmProbe {
    path: FilePath,
    modified: Option<Duration>,
    size: u64,
    at: u64,
    reads_left: u8,
    is_over: bool,
    length: Option<Duration>,
}

struct Frame<'a> {
    kind: &'a [u8],
    head: u64,
    size: u64,
}

impl FilmProbe {
    pub fn path(&self) -> &FilePath {
        &self.path
    }

    pub fn next(&self) -> Option<FilmPart> {
        let left = self.size.saturating_sub(self.at);
        let goes_on = !self.is_over && self.reads_left > 0 && left > SHORT_HEAD;

        goes_on.then(|| FilmPart {
            from: self.at,
            length: left.min(BYTES_READ_AT_ONCE),
        })
    }

    pub fn took(&mut self, bytes: &[u8]) {
        self.reads_left = self.reads_left.saturating_sub(1);

        let mut offset = 0_u64;

        while let Some(rest) = usize::try_from(offset).ok().and_then(|at| bytes.get(at..)) {
            let Some(frame) = Frame::read(rest) else {
                break;
            };

            if frame.kind == FILM_HEAD {
                self.length = length_in(rest, frame.head);
                self.is_over = true;
                return;
            }

            let step = if frame.kind == FILM {
                frame.head
            } else {
                frame.size
            };

            if step < SHORT_HEAD {
                self.is_over = true;
                return;
            }

            offset = offset.saturating_add(step);
        }

        self.is_over = offset == 0;
        self.at = self.at.saturating_add(offset);
    }

    pub fn failed(&mut self) {
        self.is_over = true;
    }

    pub(super) fn of(path: FilePath, modified: Option<Duration>, size: u64) -> Self {
        Self {
            path,
            modified,
            size,
            at: 0,
            reads_left: MOST_READS,
            is_over: false,
            length: None,
        }
    }

    pub(crate) fn end(self) -> (FilePath, Option<Duration>, Option<Duration>) {
        (self.path, self.modified, self.length)
    }
}

impl<'a> Frame<'a> {
    fn read(bytes: &'a [u8]) -> Option<Self> {
        let size = u64::from(number(bytes, 0)?);
        let kind = bytes.get(4..8)?;

        if size == SIZE_FOLLOWS {
            Some(Self {
                kind,
                head: LONG_HEAD,
                size: large_number(bytes, 8)?,
            })
        } else {
            Some(Self {
                kind,
                head: SHORT_HEAD,
                size,
            })
        }
    }
}

fn length_in(film_head: &[u8], head: u64) -> Option<Duration> {
    let content = film_head.get(usize::try_from(head).ok()?..)?;
    let is_long = *content.first()? == 1;

    let (a_second, ticks) = if is_long {
        (number(content, 20)?, large_number(content, 24)?)
    } else {
        (number(content, 12)?, u64::from(number(content, 16)?))
    };

    if a_second == 0 {
        return None;
    }

    #[allow(clippy::cast_precision_loss)]
    let seconds = ticks as f64 / f64::from(a_second);

    Duration::try_from_secs_f64(seconds)
        .ok()
        .filter(|length| !length.is_zero())
}

fn number(bytes: &[u8], at: usize) -> Option<u32> {
    let four = bytes.get(at..at + 4)?.try_into().ok()?;

    Some(u32::from_be_bytes(four))
}

fn large_number(bytes: &[u8], at: usize) -> Option<u64> {
    let eight = bytes.get(at..at + 8)?.try_into().ok()?;

    Some(u64::from_be_bytes(eight))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(kind: [u8; 4], content: &[u8]) -> Vec<u8> {
        let size = u32::try_from(content.len() + 8).unwrap();

        [size.to_be_bytes().as_slice(), &kind, content].concat()
    }

    fn film_head(a_second: u32, ticks: u32) -> Vec<u8> {
        let mut content = vec![0; 12];

        content.extend(a_second.to_be_bytes());
        content.extend(ticks.to_be_bytes());
        content.extend([0; 80]);
        frame(*FILM, &frame(*FILM_HEAD, &content))
    }

    fn measured(file: &[u8]) -> (Option<Duration>, usize) {
        let path = FilePath::parse("timelapse/a.mp4").unwrap();
        let mut probe = FilmProbe::of(path, None, file.len() as u64);
        let mut reads = 0;

        while let Some(part) = probe.next() {
            let from = usize::try_from(part.from).unwrap();
            let length = usize::try_from(part.length).unwrap();

            probe.took(&file[from..from + length]);
            reads += 1;
        }

        (probe.end().2, reads)
    }

    #[test]
    fn the_length_stands_at_the_front_of_a_film_made_to_be_streamed() {
        let film = [
            frame(*b"ftyp", &[0; 24]),
            film_head(1000, 12_500),
            frame(*b"mdat", &[0; 5000]),
        ]
        .concat();

        assert_eq!(measured(&film), (Some(Duration::from_millis(12_500)), 1));
    }

    #[test]
    fn a_film_whose_head_comes_last_is_read_there_and_not_as_a_whole() {
        let film = [
            frame(*b"ftyp", &[0; 24]),
            frame(*b"mdat", &vec![0; 900_000]),
            film_head(90_000, 180_000),
        ]
        .concat();

        assert_eq!(measured(&film), (Some(Duration::from_secs(2)), 2));
    }

    #[test]
    fn a_large_size_is_followed_too() {
        let mut large = vec![0, 0, 0, 1];

        large.extend(b"mdat");
        large.extend(4000_u64.to_be_bytes());
        large.extend([0; 4000 - 16]);
        large.extend(film_head(10, 30));

        assert_eq!(measured(&large), (Some(Duration::from_secs(3)), 2));
    }

    #[test]
    fn what_is_no_film_or_is_cut_short_has_no_length_and_ends() {
        let endless = [frame(*b"free", &[0; 2000]).repeat(20)].concat();
        let cut_short = &film_head(1000, 5000)[..24];

        for (file, most_reads) in [
            (&[][..], 0),
            (&[0; 5000][..], 1),
            (b"not a film at all, only text".as_slice(), 1),
            (cut_short, 2),
            (&endless, usize::from(MOST_READS)),
        ] {
            let (length, reads) = measured(file);

            assert_eq!(length, None);
            assert!(reads <= most_reads, "{reads} of {most_reads}");
        }
    }
}
