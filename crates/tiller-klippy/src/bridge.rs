use crate::{SocketReader, SocketWriter};

#[derive(Debug)]
pub struct Bridge {
    pub reader: SocketReader,
    pub writer: SocketWriter,
}
