use thiserror::Error;

use crate::{format, words_of_a_refusal};

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum ViewerError {
    #[error("the file is not on the printer any more")]
    Gone,
    #[error("the printer did not let this app read the file")]
    NotLetIn,
    #[error("{words}")]
    RefusedInWords { words: String },
    #[error("the printer answered with status {0} instead of the file")]
    Answered(u16),
    #[error("the connection broke before the whole file was there")]
    Lost,
    #[error("this browser cannot read a file piece by piece")]
    NoPieces,
}

impl ViewerError {
    pub fn of_an_answer(status: u16, body: &[u8]) -> Self {
        match (status, words_of_a_refusal(body)) {
            (404, _) => Self::Gone,
            (401 | 403, None) => Self::NotLetIn,
            (_, Some(words)) => Self::RefusedInWords { words },
            (status, None) => Self::Answered(status),
        }
    }

    pub fn sentence(&self) -> String {
        format::sentence(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_is_gone_is_told_apart_from_one_that_may_not_be_read() {
        let refused = br#"{"error": {"code": 403, "message": "File is loaded"}}"#;

        assert_eq!(ViewerError::of_an_answer(404, b""), ViewerError::Gone);
        assert_eq!(ViewerError::of_an_answer(401, b""), ViewerError::NotLetIn);
        assert_eq!(
            ViewerError::of_an_answer(403, refused).sentence(),
            "File is loaded."
        );
        assert_eq!(
            ViewerError::of_an_answer(502, b"<html>").sentence(),
            "The printer answered with status 502 instead of the file."
        );
    }
}
