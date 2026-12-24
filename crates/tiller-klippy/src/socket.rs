use std::{
    collections::VecDeque,
    io::{self, ErrorKind},
    path::Path,
};

use tiller_firmware::{FirmwareError, Peer};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{
        UnixStream,
        unix::{OwnedReadHalf, OwnedWriteHalf},
    },
};

use crate::{
    KlippyError,
    frame::{FrameReader, TERMINATOR},
};

const READ_SIZE: usize = 64 * 1024;

#[derive(Debug)]
pub struct SocketReader {
    half: OwnedReadHalf,
    peer: Option<Peer>,
    frames: FrameReader,
    messages: VecDeque<Vec<u8>>,
    buffer: Vec<u8>,
}

#[derive(Debug)]
pub struct SocketWriter {
    half: OwnedWriteHalf,
}

pub async fn connect(path: &Path) -> Result<(SocketReader, SocketWriter), KlippyError> {
    let stream = UnixStream::connect(path)
        .await
        .map_err(|source| KlippyError::Connect {
            path: path.to_owned(),
            source,
        })?;
    let peer = stream.peer_cred().ok().map(|credentials| Peer {
        process: credentials.pid().and_then(|id| u32::try_from(id).ok()),
        user: credentials.uid(),
    });
    let (reader, writer) = stream.into_split();

    Ok((
        SocketReader {
            half: reader,
            peer,
            frames: FrameReader::default(),
            messages: VecDeque::new(),
            buffer: vec![0; READ_SIZE],
        },
        SocketWriter { half: writer },
    ))
}

impl SocketReader {
    pub fn peer(&self) -> Option<Peer> {
        self.peer
    }

    pub async fn next(&mut self) -> Result<Vec<u8>, KlippyError> {
        loop {
            if let Some(message) = self.messages.pop_front() {
                return Ok(message);
            }

            let length = self.half.read(&mut self.buffer).await.map_err(read_error)?;

            if length == 0 {
                return Err(FirmwareError::HungUp.into());
            }

            self.messages
                .extend(self.frames.feed(&self.buffer[..length])?);
        }
    }
}

impl SocketWriter {
    pub async fn send(&mut self, message: &[u8]) -> Result<(), KlippyError> {
        let mut framed = Vec::with_capacity(message.len() + 1);

        framed.extend_from_slice(message);
        framed.push(TERMINATOR);

        self.half
            .write_all(&framed)
            .await
            .map_err(KlippyError::Write)
    }
}

fn read_error(source: io::Error) -> KlippyError {
    match source.kind() {
        ErrorKind::ConnectionReset => FirmwareError::HungUp.into(),
        _ => KlippyError::Read(source),
    }
}
