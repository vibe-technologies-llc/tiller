use bytes::{Bytes, BytesMut};
use tokio::io::{AsyncRead, AsyncReadExt as _, BufReader};

use crate::CameraError;

const HEAD: usize = 8;
const LONG_HEAD: usize = 16;
const LENGTH_FOLLOWS: u32 = 1;
const AVC_CONFIGURATION: &[u8] = b"avcC";
const KIND_OF_A_UNIT: u8 = 0x1f;
const A_WHOLE_PICTURE: u8 = 5;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VideoPiece {
    Begins { codec: String, head: Bytes },
    Fragment { data: Bytes, is_keyframe: bool },
}

pub struct VideoReader<R> {
    source: BufReader<R>,
    longest: usize,
    kept: BytesMut,
}

struct Part {
    kind: [u8; 4],
    starts: usize,
}

impl<R: AsyncRead + Unpin> VideoReader<R> {
    pub fn new(source: R, longest: usize) -> Self {
        Self {
            source: BufReader::with_capacity(64 * 1024, source),
            longest,
            kept: BytesMut::new(),
        }
    }

    pub async fn next(&mut self) -> Result<Option<VideoPiece>, CameraError> {
        loop {
            let Some(part) = self.next_part().await? else {
                return Ok(None);
            };

            match &part.kind {
                b"moov" => {
                    let head = self.kept.split().freeze();
                    let codec = codec_in(&head).ok_or(CameraError::NoVideoStream)?;

                    return Ok(Some(VideoPiece::Begins { codec, head }));
                }

                b"mdat" => {
                    let is_keyframe = holds_a_whole_picture(&self.kept[part.starts..]);
                    let data = self.kept.split().freeze();

                    return Ok(Some(VideoPiece::Fragment { data, is_keyframe }));
                }

                b"ftyp" | b"moof" => {}
                _ => self.kept.truncate(part.starts - HEAD),
            }
        }
    }

    async fn next_part(&mut self) -> Result<Option<Part>, CameraError> {
        let begins = self.kept.len();
        let mut head = [0; HEAD];

        match self.source.read_exact(&mut head).await {
            Ok(_) => {}
            Err(_) => return Ok(None),
        }

        let [a, b, c, d, kind @ ..] = head;

        let told = u32::from_be_bytes([a, b, c, d]);

        if told == LENGTH_FOLLOWS || (told as usize) < HEAD {
            return Err(CameraError::NoVideoStream);
        }

        let length = told as usize;

        if begins + length > self.longest.max(LONG_HEAD) {
            return Err(CameraError::FragmentTooLarge(self.longest));
        }

        self.kept.extend_from_slice(&head);
        self.kept.resize(begins + length, 0);
        self.source
            .read_exact(&mut self.kept[begins + HEAD..])
            .await
            .map_err(CameraError::Unreadable)?;

        Ok(Some(Part {
            kind,
            starts: begins + HEAD,
        }))
    }
}

fn codec_in(head: &[u8]) -> Option<String> {
    let at = head
        .windows(AVC_CONFIGURATION.len())
        .position(|window| window == AVC_CONFIGURATION)?;
    let [_version, profile, constraints, level, ..] = *head.get(at + 4..)? else {
        return None;
    };

    Some(format!("avc1.{profile:02X}{constraints:02X}{level:02X}"))
}

fn holds_a_whole_picture(mut units: &[u8]) -> bool {
    while let [a, b, c, d, first, ..] = *units {
        if first & KIND_OF_A_UNIT == A_WHOLE_PICTURE {
            return true;
        }

        let length = u32::from_be_bytes([a, b, c, d]) as usize;

        units = units.get(length.saturating_add(4)..).unwrap_or_default();
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(kind: [u8; 4], inside: &[u8]) -> Vec<u8> {
        let length = u32::try_from(HEAD + inside.len()).unwrap();

        [&length.to_be_bytes(), &kind[..], inside].concat()
    }

    #[tokio::test]
    async fn a_stream_is_a_head_and_then_its_pictures() {
        let head = [
            part(*b"ftyp", b"iso5"),
            part(*b"moov", b"....avcC\x01\x64\x00\x1f\xff"),
        ]
        .concat();
        let whole = [
            part(*b"moof", b"1"),
            part(*b"mdat", &[0, 0, 0, 2, 6, 0, 0, 0, 0, 1, 0x65]),
        ]
        .concat();
        let change = [part(*b"moof", b"2"), part(*b"mdat", &[0, 0, 0, 1, 0x41])].concat();

        let written = [&*head, &whole, &part(*b"styp", b"x"), &change].concat();
        let mut reader = VideoReader::new(&*written, 1000);

        assert_eq!(
            reader.next().await.unwrap(),
            Some(VideoPiece::Begins {
                codec: "avc1.64001F".to_owned(),
                head: head.into(),
            })
        );
        assert_eq!(
            reader.next().await.unwrap(),
            Some(VideoPiece::Fragment {
                data: whole.into(),
                is_keyframe: true,
            })
        );
        assert_eq!(
            reader.next().await.unwrap(),
            Some(VideoPiece::Fragment {
                data: change.into(),
                is_keyframe: false,
            })
        );
        assert_eq!(reader.next().await.unwrap(), None);
    }

    #[tokio::test]
    async fn what_is_too_large_or_no_video_is_refused() {
        let large = part(*b"mdat", &[0; 2000]);
        let next = async |written: &[u8]| VideoReader::new(written, 1000).next().await;

        assert!(matches!(
            next(&large).await,
            Err(CameraError::FragmentTooLarge(1000))
        ));
        assert!(matches!(
            next(b"\0\0\0\x03text").await,
            Err(CameraError::NoVideoStream)
        ));
    }
}
