use std::{
    io::{self, BufRead, Read as _},
    time::Duration,
};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::assistant::reply::Reply;

pub const WELCOME: &str = "welcome";
pub const OFF: &str = "off";
pub const FULL: &str = "full";

pub const LONGEST_LINE: usize = 256 * 1024;
pub const WRITTEN_WITHIN: Duration = Duration::from_secs(5);

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Said {
    Hello {
        client: String,
    },
    Ask {
        id: u64,
        client: String,
        tool: String,
        arguments: Value,
    },
    Cancel {
        id: u64,
    },
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Told {
    pub id: u64,
    pub reply: Reply,
}

pub fn read_line(stream: &mut impl BufRead, longest: usize) -> io::Result<Option<Vec<u8>>> {
    let mut line = Vec::new();
    let most = u64::try_from(longest).unwrap_or(u64::MAX).saturating_add(1);

    stream.take(most).read_until(b'\n', &mut line)?;

    if line.last() == Some(&b'\n') {
        line.pop();
        return Ok(Some(line));
    }

    if line.len() > longest {
        return Err(io::ErrorKind::InvalidData.into());
    }

    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_read_whole_or_not_at_all() {
        let mut stream = &b"first\nsecond\nunfinished"[..];

        assert_eq!(read_line(&mut stream, 6).unwrap().unwrap(), b"first");
        assert_eq!(read_line(&mut stream, 6).unwrap().unwrap(), b"second");
        assert!(read_line(&mut stream, 6).is_err());
        assert_eq!(read_line(&mut &b"cut off"[..], 20).unwrap(), None);
    }
}
