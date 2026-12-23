use bytes::{Bytes, BytesMut};
use tokio::{
    io::{AsyncBufReadExt as _, AsyncRead, AsyncReadExt as _, BufReader},
    time::Instant,
};

use crate::{CameraError, jpeg};

const LONGEST_LINE: u64 = 256;
const MOST_LINES_OF_A_HEAD: usize = 16;
const LENGTH: &str = "content-length";

#[derive(Clone, Debug)]
pub struct Picture {
    pub jpeg: Bytes,
    pub taken: Instant,
    pub is_settled: bool,
}

pub struct PictureReader<R> {
    source: BufReader<R>,
    longest: usize,
}

impl<R: AsyncRead + Unpin> PictureReader<R> {
    pub fn new(source: R, longest: usize) -> Self {
        Self {
            source: BufReader::with_capacity(64 * 1024, source),
            longest,
        }
    }

    pub async fn next(&mut self) -> Result<Option<Bytes>, CameraError> {
        loop {
            let Some(length) = self.length_of_the_next().await? else {
                return Ok(None);
            };

            if length > self.longest {
                return Err(CameraError::PictureTooLarge(self.longest));
            }

            let mut picture = BytesMut::zeroed(length);

            self.source
                .read_exact(&mut picture)
                .await
                .map_err(CameraError::Unreadable)?;

            if let Some(whole) = jpeg::whole(picture.freeze()) {
                return Ok(Some(whole));
            }
        }
    }

    async fn length_of_the_next(&mut self) -> Result<Option<usize>, CameraError> {
        let mut length = None;
        let mut line = String::new();

        for _ in 0..MOST_LINES_OF_A_HEAD {
            line.clear();

            let read = (&mut self.source)
                .take(LONGEST_LINE)
                .read_line(&mut line)
                .await
                .map_err(CameraError::Unreadable)?;

            if read == 0 {
                return Ok(None);
            }

            let line = line.trim();

            if line.is_empty() && length.is_some() {
                return Ok(length);
            }

            if let Some((name, value)) = line.split_once(':')
                && name.eq_ignore_ascii_case(LENGTH)
            {
                length = value.trim().parse().ok();
            }
        }

        Err(CameraError::NoPictureStream)
    }
}

#[derive(Debug)]
pub struct Pace {
    frames_per_second: f64,
    credit: f64,
    last: Option<Instant>,
}

impl Pace {
    pub fn new(frames_per_second: u32) -> Self {
        Self {
            frames_per_second: f64::from(frames_per_second),
            credit: 1.0,
            last: None,
        }
    }

    pub fn takes(&mut self, now: Instant) -> bool {
        let passed = self.last.map_or(0.0, |last| {
            (now - last).as_secs_f64() * self.frames_per_second
        });

        self.last = Some(now);
        self.credit = (self.credit + passed).min(1.5);

        let is_due = self.credit >= 0.95;

        if is_due {
            self.credit = (self.credit - 1.0).max(-0.05);
        }

        is_due
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    const JPEG: &[u8] = &[0xff, 0xd8, 0xff, 0xc4, 0, 2, 0xff, 0xda, 0, 2, 5];

    fn part(picture: &[u8]) -> Vec<u8> {
        let head = format!(
            "--ffmpeg\r\nContent-type: image/jpeg\r\nContent-length: {}\r\n\r\n",
            picture.len()
        );

        [head.as_bytes(), picture, b"\r\n"].concat()
    }

    #[tokio::test]
    async fn pictures_are_told_apart_and_broken_ones_left_out() {
        let written = [part(JPEG), part(b"no picture"), part(JPEG)].concat();
        let mut reader = PictureReader::new(&*written, 100);

        assert_eq!(reader.next().await.unwrap().unwrap(), JPEG);
        assert_eq!(reader.next().await.unwrap().unwrap(), JPEG);
        assert_eq!(reader.next().await.unwrap(), None);
    }

    #[tokio::test]
    async fn a_picture_larger_than_allowed_is_never_held() {
        let written = part(&[0; 200]);

        assert!(matches!(
            PictureReader::new(&*written, 100).next().await,
            Err(CameraError::PictureTooLarge(100))
        ));
        assert!(matches!(
            PictureReader::new(&*b"x\r\n".repeat(50), 100).next().await,
            Err(CameraError::NoPictureStream)
        ));
    }

    #[test]
    fn a_camera_that_is_faster_than_asked_is_thinned_out_evenly() {
        let start = Instant::now();
        let taken = |camera: u32, wanted: u32| {
            let mut pace = Pace::new(wanted);

            (0..camera * 10)
                .filter(|frame| {
                    let at = f64::from(*frame) / f64::from(camera);

                    pace.takes(start + Duration::from_secs_f64(at))
                })
                .count()
        };

        assert_eq!(taken(15, 15), 150);
        assert!((149..=151).contains(&taken(30, 15)), "{}", taken(30, 15));
        assert!((98..=102).contains(&taken(30, 10)), "{}", taken(30, 10));
        assert_eq!(taken(5, 15), 50);
    }
}
