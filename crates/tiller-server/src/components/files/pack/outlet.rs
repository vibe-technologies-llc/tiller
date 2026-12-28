use std::{
    io::{self, Write},
    mem,
    time::Duration,
};

use bytes::Bytes;
use tokio::{runtime::Handle, sync::mpsc};

pub const PIECES_AHEAD: usize = 4;

const PIECE: usize = 64 * 1024;

pub enum Piece {
    Part(Bytes),
    Whole,
}

pub struct Outlet {
    sender: mpsc::Sender<Piece>,
    gathered: Vec<u8>,
    runtime: Handle,
    stall: Duration,
}

impl Outlet {
    pub fn new(sender: mpsc::Sender<Piece>, stall: Duration) -> Self {
        Self {
            sender,
            gathered: Vec::with_capacity(PIECE),
            runtime: Handle::current(),
            stall,
        }
    }

    pub fn is_left(&self) -> bool {
        self.sender.is_closed()
    }

    pub fn end_whole(&mut self) {
        if let Err(error) = self.send(Piece::Whole) {
            tracing::debug!(%error, "the end of an archive was not taken");
        }
    }

    fn send(&self, piece: Piece) -> io::Result<()> {
        self.runtime
            .block_on(self.sender.send_timeout(piece, self.stall))
            .map_err(|error| match error {
                mpsc::error::SendTimeoutError::Timeout(_) => io::ErrorKind::TimedOut.into(),
                mpsc::error::SendTimeoutError::Closed(_) => io::ErrorKind::BrokenPipe.into(),
            })
    }

    fn pass_on(&mut self) -> io::Result<()> {
        if self.gathered.is_empty() {
            return Ok(());
        }

        let part = mem::replace(&mut self.gathered, Vec::with_capacity(PIECE));

        self.send(Piece::Part(part.into()))
    }
}

impl Write for Outlet {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.is_left() {
            return Err(io::ErrorKind::BrokenPipe.into());
        }

        let taken = bytes.len().min(PIECE - self.gathered.len());

        self.gathered.extend_from_slice(&bytes[..taken]);

        if self.gathered.len() == PIECE {
            self.pass_on()?;
        }

        Ok(taken)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.pass_on()
    }
}

pub async fn next_part(
    mut receiver: mpsc::Receiver<Piece>,
) -> io::Result<Option<(Bytes, mpsc::Receiver<Piece>)>> {
    match receiver.recv().await {
        Some(Piece::Part(part)) => Ok(Some((part, receiver))),
        Some(Piece::Whole) => Ok(None),
        None => Err(io::ErrorKind::UnexpectedEof.into()),
    }
}
