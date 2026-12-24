use std::mem;

use crate::LinkError;

const LARGEST_HEAD: usize = 16 * 1024;
const LONGEST_BOUNDARY: usize = 200;
const LINE_END: usize = 2;
const KIND: &str = "multipart/x-mixed-replace";
const ENDS_OF_A_HEAD: [&[u8]; 2] = [b"\r\n\r\n", b"\n\n"];

pub struct Parts {
    boundary: Vec<u8>,
    largest: usize,
    unread: Vec<u8>,
    looked_through: usize,
    place: Place,
}

#[derive(Clone, Copy)]
enum Place {
    BeforeABoundary,
    InTheHead,
    InAPicture { length: Option<usize> },
}

impl Parts {
    pub fn announced_in(kind: &str, largest: usize) -> Option<Self> {
        let (kind, details) = kind.split_once(';')?;
        let named = details.split(';').find_map(|detail| {
            let (name, value) = detail.split_once('=')?;

            name.trim()
                .eq_ignore_ascii_case("boundary")
                .then(|| value.trim().trim_matches('"').trim_start_matches('-'))
        })?;
        let is_fit = (1..=LONGEST_BOUNDARY).contains(&named.len());

        (kind.trim().eq_ignore_ascii_case(KIND) && is_fit).then(|| Self {
            boundary: format!("--{named}").into_bytes(),
            largest,
            unread: Vec::new(),
            looked_through: 0,
            place: Place::BeforeABoundary,
        })
    }

    pub fn take(&mut self, piece: &[u8]) {
        self.unread.extend_from_slice(piece);
    }

    pub fn next_picture(&mut self) -> Result<Option<Vec<u8>>, LinkError> {
        loop {
            match self.place {
                Place::BeforeABoundary => {
                    let Some(at) = self.find(&self.boundary) else {
                        self.forget_all_but_a_boundary();
                        return Ok(None);
                    };

                    self.unread.drain(..at + self.boundary.len());
                    self.go_on(Place::InTheHead);
                }

                Place::InTheHead => {
                    let end = ENDS_OF_A_HEAD
                        .iter()
                        .filter_map(|end| Some((self.find(end)?, end.len())))
                        .min();
                    let Some((at, end)) = end else {
                        return self.wait_within(LARGEST_HEAD, ENDS_OF_A_HEAD[0].len());
                    };

                    if at > LARGEST_HEAD {
                        return Err(LinkError::TooLarge);
                    }

                    let length = length_in(&self.unread[..at]);

                    if length.is_some_and(|length| length > self.largest) {
                        return Err(LinkError::TooLarge);
                    }

                    self.unread.drain(..at + end);
                    self.go_on(Place::InAPicture { length });
                }

                Place::InAPicture {
                    length: Some(length),
                } => {
                    if self.unread.len() < length {
                        return Ok(None);
                    }

                    let rest = self.unread.split_off(length);
                    let picture = mem::replace(&mut self.unread, rest);

                    self.go_on(Place::BeforeABoundary);
                    return Ok(Some(picture));
                }

                Place::InAPicture { length: None } => {
                    let Some(at) = self.find(&self.boundary) else {
                        let most = self.largest.saturating_add(LINE_END);

                        return self.wait_within(most, self.boundary.len());
                    };

                    let rest = self.unread.split_off(at);
                    let mut picture = mem::replace(&mut self.unread, rest);

                    without_the_line_end(&mut picture);

                    if picture.len() > self.largest {
                        return Err(LinkError::TooLarge);
                    }

                    self.go_on(Place::BeforeABoundary);
                    return Ok(Some(picture));
                }
            }
        }
    }

    fn find(&self, sought: &[u8]) -> Option<usize> {
        self.unread[self.looked_through..]
            .windows(sought.len())
            .position(|window| window == sought)
            .map(|at| at + self.looked_through)
    }

    fn go_on(&mut self, place: Place) {
        self.place = place;
        self.looked_through = 0;
    }

    fn wait_within(&mut self, most: usize, sought: usize) -> Result<Option<Vec<u8>>, LinkError> {
        if self.unread.len() > most + sought {
            return Err(LinkError::TooLarge);
        }

        self.looked_through = self.unread.len().saturating_sub(sought);
        Ok(None)
    }

    fn forget_all_but_a_boundary(&mut self) {
        let of_no_use = self.unread.len().saturating_sub(self.boundary.len());

        self.unread.drain(..of_no_use);
    }
}

fn length_in(head: &[u8]) -> Option<usize> {
    head.split(|byte| *byte == b'\n').find_map(|line| {
        let (name, value) = str::from_utf8(line).ok()?.split_once(':')?;

        name.trim()
            .eq_ignore_ascii_case("content-length")
            .then(|| value.trim().parse().ok())
            .flatten()
    })
}

fn without_the_line_end(picture: &mut Vec<u8>) {
    if picture.last() == Some(&b'\n') {
        picture.pop();
    }

    if picture.last() == Some(&b'\r') {
        picture.pop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KIND_OF_A_STREAMER: &str = "multipart/x-mixed-replace;boundary=boundarydonotcross";

    fn all_of(kind: &str, stream: &[u8], at_once: usize) -> Vec<Vec<u8>> {
        let mut parts = Parts::announced_in(kind, 100).unwrap();
        let mut found = Vec::new();

        for piece in stream.chunks(at_once) {
            parts.take(piece);

            while let Some(picture) = parts.next_picture().unwrap() {
                found.push(picture);
            }
        }

        found
    }

    #[test]
    fn pictures_are_found_however_the_stream_is_cut_into_pieces() {
        let stream = b"--boundarydonotcross\r\nContent-Type: image/jpeg\r\nContent-Length: 5\r\n\
                       X-Timestamp: 1.5\r\n\r\nfirst\r\n--boundarydonotcross\r\n\
                       content-length:  6\r\n\r\nsecond\r\n--boundarydonotcross\r\n";

        for at_once in 1..stream.len() {
            assert_eq!(
                all_of(KIND_OF_A_STREAMER, stream, at_once),
                [&b"first"[..], b"second"],
                "{at_once}"
            );
        }
    }

    #[test]
    fn a_picture_without_a_length_ends_at_the_next_boundary() {
        let stream = b"--frame\n\nfirst\r\n--frame\r\nContent-Type: image/jpeg\r\n\r\nsecond\n\
                       --frame\r\n";

        for at_once in 1..stream.len() {
            assert_eq!(
                all_of(
                    "Multipart/X-Mixed-Replace; charset=x; Boundary=\"--frame\"",
                    stream,
                    at_once
                ),
                [&b"first"[..], b"second"],
                "{at_once}"
            );
        }
    }

    #[test]
    fn a_picture_that_is_too_large_is_refused_before_it_is_kept() {
        let refused = |stream: &[u8]| {
            let mut parts = Parts::announced_in(KIND_OF_A_STREAMER, 10).unwrap();

            parts.take(stream);
            matches!(parts.next_picture(), Err(LinkError::TooLarge))
        };

        assert!(refused(
            b"--boundarydonotcross\r\nContent-Length: 11\r\n\r\n"
        ));
        assert!(refused(
            &[&b"--boundarydonotcross\r\n\r\n"[..], &[7; 100]].concat()
        ));
        assert!(refused(
            &[&b"--boundarydonotcross"[..], &vec![b'x'; 20 * 1024]].concat()
        ));
    }

    #[test]
    fn what_is_too_large_is_refused_also_when_its_end_came_with_it() {
        let outcome = |stream: &[u8]| {
            let mut parts = Parts::announced_in(KIND_OF_A_STREAMER, 10).unwrap();

            parts.take(stream);
            parts.next_picture()
        };
        let bare = |length: usize| {
            [
                &b"--boundarydonotcross\r\n\r\n"[..],
                &vec![7; length],
                b"\r\n--boundarydonotcross",
            ]
            .concat()
        };
        let long_head = [
            &b"--boundarydonotcross\r\nX: "[..],
            &vec![b'x'; LARGEST_HEAD],
            b"\r\n\r\n",
        ]
        .concat();

        assert!(matches!(outcome(&bare(10)), Ok(Some(picture)) if picture.len() == 10));
        assert!(matches!(outcome(&bare(11)), Err(LinkError::TooLarge)));
        assert!(matches!(outcome(&long_head), Err(LinkError::TooLarge)));
    }

    #[test]
    fn what_is_no_stream_of_pictures_is_told_apart() {
        for kind in [
            "text/html; charset=utf-8",
            "image/jpeg",
            "multipart/x-mixed-replace",
            "multipart/x-mixed-replace; boundary=",
            "multipart/x-mixed-replace; boundary=--",
        ] {
            assert!(Parts::announced_in(kind, 10).is_none(), "{kind}");
        }
    }
}
