use std::{
    io::{self, ErrorKind, Read, Write},
    os::unix::net::UnixStream,
    task::{Context, Poll},
};

use tokio::net::UnixStream as WatchedStream;

pub const TERMINATOR: u8 = 0x03;

const READ_SIZE: usize = 16 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Health {
    Open,
    Closed,
}

#[derive(Debug)]
pub struct Link {
    direct: UnixStream,
    watched: WatchedStream,
    unread: Vec<u8>,
    unsent: Vec<u8>,
}

impl Link {
    pub fn new(direct: UnixStream) -> io::Result<Self> {
        direct.set_nonblocking(true)?;

        Ok(Self {
            watched: WatchedStream::from_std(direct.try_clone()?)?,
            direct,
            unread: Vec::new(),
            unsent: Vec::new(),
        })
    }

    pub fn queue(&mut self, message: &[u8]) {
        self.unsent.extend_from_slice(message);
        self.unsent.push(TERMINATOR);
    }

    pub fn has_backlog(&self) -> bool {
        !self.unsent.is_empty()
    }

    pub fn read(&mut self) -> Health {
        read_all(|part| self.direct.read(part), &mut self.unread)
    }

    pub fn write(&mut self) -> Health {
        write_all(|part| self.direct.write(part), &mut self.unsent)
    }

    pub fn poll_read(&mut self, context: &mut Context) -> Health {
        while let Poll::Ready(ready) = self.watched.poll_read_ready(context) {
            if ready.is_err()
                || read_all(|part| self.watched.try_read(part), &mut self.unread) == Health::Closed
            {
                return Health::Closed;
            }
        }

        Health::Open
    }

    pub fn poll_write(&mut self, context: &mut Context) -> Health {
        while !self.unsent.is_empty()
            && let Poll::Ready(ready) = self.watched.poll_write_ready(context)
        {
            if ready.is_err()
                || write_all(|part| self.watched.try_write(part), &mut self.unsent)
                    == Health::Closed
            {
                return Health::Closed;
            }
        }

        Health::Open
    }

    pub fn take_messages(&mut self) -> Vec<Vec<u8>> {
        let Some(end) = self.unread.iter().rposition(|byte| *byte == TERMINATOR) else {
            return Vec::new();
        };
        let rest = self.unread.split_off(end + 1);
        let mut whole = std::mem::replace(&mut self.unread, rest);

        whole.pop();
        whole
            .split(|byte| *byte == TERMINATOR)
            .map(<[u8]>::to_vec)
            .collect()
    }
}

fn read_all(mut read: impl FnMut(&mut [u8]) -> io::Result<usize>, unread: &mut Vec<u8>) -> Health {
    let mut buffer = [0; READ_SIZE];

    loop {
        match read(&mut buffer) {
            Ok(0) => return Health::Closed,
            Ok(length) => unread.extend_from_slice(&buffer[..length]),
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(error) if error.kind() == ErrorKind::WouldBlock => return Health::Open,
            Err(_) => return Health::Closed,
        }
    }
}

fn write_all(mut write: impl FnMut(&[u8]) -> io::Result<usize>, unsent: &mut Vec<u8>) -> Health {
    let mut sent = 0;

    let health = loop {
        if sent == unsent.len() {
            break Health::Open;
        }

        match write(&unsent[sent..]) {
            Ok(length) => sent += length,
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(error) if error.kind() == ErrorKind::WouldBlock => break Health::Open,
            Err(_) => break Health::Closed,
        }
    };

    unsent.drain(..sent);
    health
}
