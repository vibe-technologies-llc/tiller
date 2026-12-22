use serde_json::Value;

use crate::KlippyError;

pub const TERMINATOR: u8 = 0x03;

const LONGEST_MESSAGE: usize = 64 * 1024 * 1024;

pub fn frame(message: &Value) -> Vec<u8> {
    let mut bytes = message.to_string().into_bytes();

    bytes.push(TERMINATOR);
    bytes
}

#[derive(Debug, Default)]
pub struct FrameReader {
    unread: Vec<u8>,
}

impl FrameReader {
    pub fn feed(&mut self, bytes: &[u8]) -> Result<Vec<Value>, KlippyError> {
        let mut messages = Vec::new();
        let mut rest = bytes;

        while let Some(end) = rest.iter().position(|byte| *byte == TERMINATOR) {
            self.unread.extend_from_slice(&rest[..end]);
            rest = &rest[end + 1..];

            messages.push(serde_json::from_slice(&self.unread)?);
            self.unread.clear();
        }

        if self.unread.len() + rest.len() > LONGEST_MESSAGE {
            return Err(KlippyError::MessageTooLong {
                limit: LONGEST_MESSAGE,
            });
        }

        self.unread.extend_from_slice(rest);

        Ok(messages)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn messages_are_whole_however_the_socket_cuts_them() {
        let sent = [json!({"id": 1}), json!({"id": 2, "text": "°C"})];
        let bytes: Vec<u8> = sent.iter().flat_map(frame).collect();

        for size in 1..=bytes.len() {
            let mut reader = FrameReader::default();
            let mut read = Vec::new();

            for piece in bytes.chunks(size) {
                read.extend(reader.feed(piece).unwrap());
            }

            assert_eq!(read, sent, "in pieces of {size}");
        }
    }
}
