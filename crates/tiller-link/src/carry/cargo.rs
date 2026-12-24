use std::{
    fs::File,
    io::{self, Read as _},
    path::Path,
};

use tiller_client::Text;

use super::PIECE;
use crate::LinkError;

pub enum Cargo<'a> {
    OnDisk {
        file: File,
        path: &'a Path,
        size: u64,
        left: u64,
    },
    InHands {
        text: &'a Text,
        sent: usize,
    },
}

impl<'a> Cargo<'a> {
    pub fn on_disk(path: &'a Path) -> Result<Self, LinkError> {
        let not_read = |source| LinkError::FileNotRead {
            file: path.to_owned(),
            source,
        };

        let file = File::open(path).map_err(not_read)?;
        let size = file.metadata().map_err(not_read)?.len();

        Ok(Self::OnDisk {
            file,
            path,
            size,
            left: size,
        })
    }

    pub fn in_hands(text: &'a Text) -> Self {
        Self::InHands { text, sent: 0 }
    }

    pub fn size(&self) -> u64 {
        match self {
            Self::OnDisk { size, .. } => *size,
            Self::InHands { text, .. } => text.len() as u64,
        }
    }

    pub fn next(&mut self, piece: &mut Vec<u8>) -> Result<bool, LinkError> {
        match self {
            Self::OnDisk {
                file, path, left, ..
            } => read_on(file, path, left, piece),

            Self::InHands { text, sent } => {
                let end = text.len().min(*sent + PIECE);

                piece.clear();
                text.pieces(*sent..end)
                    .for_each(|part| piece.extend_from_slice(part));
                *sent = end;
                Ok(!piece.is_empty())
            }
        }
    }
}

fn read_on(
    file: &mut File,
    path: &Path,
    left: &mut u64,
    piece: &mut Vec<u8>,
) -> Result<bool, LinkError> {
    if *left == 0 {
        return Ok(false);
    }

    let room = usize::try_from(*left).unwrap_or(PIECE).min(PIECE);

    piece.resize(room, 0);

    loop {
        match file.read(piece) {
            Ok(0) => return Err(LinkError::FileChanged(path.to_owned())),

            Ok(read) => {
                piece.truncate(read);
                *left -= read as u64;
                return Ok(true);
            }

            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}

            Err(source) => {
                return Err(LinkError::FileNotRead {
                    file: path.to_owned(),
                    source,
                });
            }
        }
    }
}
