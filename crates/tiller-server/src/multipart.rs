use std::time::Duration;

use axum::{
    body::Bytes,
    http::{HeaderMap, header},
};
use futures_util::{Stream, StreamExt as _};
use memchr::memmem;
use percent_encoding::percent_decode_str;
use thiserror::Error;
use tokio::time::timeout;

const LONGEST_HEAD: usize = 16 * 1024;
const LONGEST_BOUNDARY: usize = 256;

const LINE_END: &str = "\r\n";
const HEAD_END: &[u8] = b"\r\n\r\n";
const LAST: &[u8] = b"--";

#[derive(Debug, Error)]
pub enum MultipartError {
    #[error("File Upload Parsing Failed")]
    Malformed,
    #[error("the upload was cut off")]
    CutOff,
    #[error("the upload stalled")]
    Stalled,
    #[error("the upload is larger than {limit} bytes")]
    TooLarge { limit: u64 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub name: String,
    pub filename: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reached {
    Contents,
    Boundary,
    End,
}

pub struct Multipart<S> {
    body: S,
    unread: Vec<u8>,
    delimiter: Vec<u8>,
    reached: Reached,
    received: u64,
    limit: u64,
    silence: Duration,
}

impl<S, E> Multipart<S>
where
    S: Stream<Item = Result<Bytes, E>> + Unpin,
{
    pub fn new(
        headers: &HeaderMap,
        body: S,
        limit: u64,
        silence: Duration,
    ) -> Result<Self, MultipartError> {
        let boundary = boundary(headers).ok_or(MultipartError::Malformed)?;

        Ok(Self {
            body,
            unread: LINE_END.into(),
            delimiter: format!("{LINE_END}--{boundary}").into_bytes(),
            reached: Reached::Contents,
            received: 0,
            limit,
            silence,
        })
    }

    pub async fn next_part(&mut self) -> Result<Option<Part>, MultipartError> {
        while self.next_piece().await?.is_some() {}

        if self.reached == Reached::End {
            return Ok(None);
        }

        while self.unread.len() < LAST.len() {
            self.receive().await?;
        }

        if self.unread.starts_with(LAST) {
            self.reached = Reached::End;

            return Ok(None);
        }

        let head = loop {
            if let Some(end) = memmem::find(&self.unread, HEAD_END) {
                break self.take(end + HEAD_END.len());
            }

            if self.unread.len() > LONGEST_HEAD {
                return Err(MultipartError::Malformed);
            }

            self.receive().await?;
        };

        self.reached = Reached::Contents;

        described(&head).map(Some).ok_or(MultipartError::Malformed)
    }

    pub async fn next_piece(&mut self) -> Result<Option<Vec<u8>>, MultipartError> {
        while self.reached == Reached::Contents {
            match memmem::find(&self.unread, &self.delimiter) {
                Some(0) => {
                    self.take(self.delimiter.len());
                    self.reached = Reached::Boundary;
                }

                Some(end) => return Ok(Some(self.take(end))),

                None => {
                    let could_be_a_boundary = self.delimiter.len() - 1;

                    match self.unread.len().checked_sub(could_be_a_boundary) {
                        None | Some(0) => self.receive().await?,
                        Some(certain) => return Ok(Some(self.take(certain))),
                    }
                }
            }
        }

        Ok(None)
    }

    pub async fn drain(&mut self) {
        while let Ok(Some(_)) = self.next_part().await {}
    }

    fn take(&mut self, length: usize) -> Vec<u8> {
        let rest = self.unread.split_off(length);

        std::mem::replace(&mut self.unread, rest)
    }

    async fn receive(&mut self) -> Result<(), MultipartError> {
        let arrived = timeout(self.silence, self.body.next())
            .await
            .map_err(|_| MultipartError::Stalled)?
            .and_then(Result::ok)
            .ok_or(MultipartError::CutOff)?;

        self.received += arrived.len() as u64;

        if self.received > self.limit {
            return Err(MultipartError::TooLarge { limit: self.limit });
        }

        self.unread.extend_from_slice(&arrived);

        Ok(())
    }
}

fn boundary(headers: &HeaderMap) -> Option<String> {
    let kind = headers.get(header::CONTENT_TYPE)?.to_str().ok()?;
    let (kind, parameters) = kind.split_once(';')?;

    if !kind.trim().eq_ignore_ascii_case("multipart/form-data") {
        return None;
    }

    parameters_of(parameters)
        .find(|(name, _)| name == "boundary")
        .map(|(_, boundary)| boundary)
        .filter(|boundary| (1..=LONGEST_BOUNDARY).contains(&boundary.len()))
}

fn described(head: &[u8]) -> Option<Part> {
    let head = str::from_utf8(head).ok()?;
    let mut lines = head.split(LINE_END);

    if !lines.next()?.trim().is_empty() {
        return None;
    }

    let disposition = lines.find_map(|line| {
        let (name, value) = line.split_once(':')?;

        name.trim()
            .eq_ignore_ascii_case("content-disposition")
            .then_some(value)
    })?;

    let (_, parameters) = disposition.split_once(';')?;
    let mut name = None;
    let mut plain = None;
    let mut encoded = None;

    for (parameter, value) in parameters_of(parameters) {
        match parameter.as_str() {
            "name" => name = Some(value),
            "filename" => plain = Some(value),
            "filename*" => encoded = decoded(&value),
            _ => {}
        }
    }

    Some(Part {
        name: name?,
        filename: encoded.or(plain),
    })
}

fn decoded(value: &str) -> Option<String> {
    let mut pieces = value.splitn(3, '\'');

    let charset = pieces.next()?;
    let text = pieces.nth(1)?;

    charset
        .eq_ignore_ascii_case("utf-8")
        .then(|| percent_decode_str(text).decode_utf8().ok())?
        .map(Into::into)
}

fn parameters_of(text: &str) -> impl Iterator<Item = (String, String)> {
    let mut rest = text;

    std::iter::from_fn(move || {
        let (name, after) = rest.trim_start_matches([';', ' ', '\t']).split_once('=')?;

        let (value, after) = if let Some(quoted) = after.strip_prefix('"') {
            unquoted(quoted)
        } else {
            let end = after.find(';').unwrap_or(after.len());

            (after[..end].trim().to_owned(), &after[end..])
        };

        rest = after;

        Some((name.trim().to_ascii_lowercase(), value))
    })
}

fn unquoted(text: &str) -> (String, &str) {
    let mut value = String::new();
    let mut characters = text.char_indices().peekable();

    while let Some((position, character)) = characters.next() {
        match character {
            '"' => return (value, &text[position + 1..]),

            '\\' => {
                let escaped = characters.next_if(|(_, next)| matches!(next, '"' | '\\'));

                value.push(escaped.map_or('\\', |(_, escaped)| escaped));
            }

            _ => value.push(character),
        }
    }

    (value, "")
}

#[cfg(test)]
mod tests;
