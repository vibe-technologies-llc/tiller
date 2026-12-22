use crate::KlippyError;

pub const TERMINATOR: u8 = 0x03;

const LONGEST_MESSAGE: usize = 64 * 1024 * 1024;

#[derive(Debug, Default)]
pub struct FrameReader {
    unread: Vec<u8>,
}

impl FrameReader {
    pub fn feed(&mut self, bytes: &[u8]) -> Result<Vec<Vec<u8>>, KlippyError> {
        let mut messages = Vec::new();
        let mut rest = bytes;

        while let Some(end) = rest.iter().position(|byte| *byte == TERMINATOR) {
            self.unread.extend_from_slice(&rest[..end]);
            rest = &rest[end + 1..];

            messages.push(std::mem::take(&mut self.unread));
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
    use super::*;

    #[test]
    fn messages_are_whole_however_the_socket_cuts_them() {
        let sent = [r#"{"id": 1}"#, r#"{"id": 2, "text": "°C"}"#];
        let bytes: Vec<u8> = sent
            .iter()
            .flat_map(|message| message.bytes().chain([TERMINATOR]))
            .collect();

        for size in 1..=bytes.len() {
            let mut reader = FrameReader::default();
            let mut read = Vec::new();

            for piece in bytes.chunks(size) {
                read.extend(reader.feed(piece).unwrap());
            }

            assert_eq!(read, sent.map(str::as_bytes), "in pieces of {size}");
        }
    }

    #[test]
    fn a_message_that_never_ends_is_given_up_on() {
        let mut reader = FrameReader::default();

        reader.feed(&vec![b' '; LONGEST_MESSAGE]).unwrap();

        assert!(matches!(
            reader.feed(b" "),
            Err(KlippyError::MessageTooLong { .. })
        ));
    }
}
