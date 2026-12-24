use std::time::Duration;

use gpui::{AsyncApp, WeakEntity};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use serde_json::{Value, json};
use tiller_client::{CallError, Session, SessionError, with_token};
use tiller_link::{Errand, Fetch, LinkError, Wanted};
use tiller_protocol::{
    Call,
    calls::{
        access::GetOneShotToken,
        checks::{CheckFile, CheckStanding, FileCheck},
        files::{GetMetadata, ListFiles, ListedFile},
    },
};

use crate::{
    assistant::{
        asking::fits_a_root,
        foreign::{self, bounded},
        limits::{CHECK_AWAITED_FOR, CHECK_LOOKED_UP_EVERY},
        reply::Reply,
        tools::Root,
    },
    connection::Connection,
};

const FETCHED_WITHIN: Duration = Duration::from_secs(15);
const LARGEST_CONFIGURATION: usize = 512 * 1024;
const LARGEST_ANSWER: usize = 64 * 1024;
const LOOKED_BACK: u64 = 2 * 1024;
const LONGEST_REFUSAL: usize = 1_000;
const NOT_IN_A_PATH: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'/')
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

const UNREACHABLE: &str = "The printer was out of reach before it answered.";
const NOT_WHAT_WAS_AGREED_TO: &str = "What it was about has changed since the person was asked. Read the printer's state again \
     before you suggest it anew.";
const NO_CHECKS: &str = "This printer's server does not check files: that needs tiller's own, tillerd. \
     get_file_details and read_file still work.";
const NO_SUCH_FILE: &str = "There is no such file. list_files names them.";

#[derive(Debug)]
pub enum Trouble {
    Ours(String),
    Theirs(String),
}

impl Trouble {
    pub fn ours(words: impl Into<String>) -> Self {
        Self::Ours(words.into())
    }

    pub fn of_a_call(problem: &CallError) -> Self {
        match problem {
            CallError::Refused(refusal) => Self::Theirs(refusal.message.clone()),
            CallError::Lost => Self::ours(UNREACHABLE),

            CallError::Unexpected { .. } => {
                Self::ours("The printer's server answered in a way tiller does not know.")
            }
        }
    }

    pub fn of_a_session(problem: &SessionError) -> Self {
        match problem {
            SessionError::NotConnected => Self::ours("tiller is not connected to the printer."),
            SessionError::NotOffered(reason) => Self::Ours(format!("Not possible now: {reason}.")),
            SessionError::NotAgreedTo(_) => Self::ours(NOT_WHAT_WAS_AGREED_TO),

            SessionError::Unwritable(_) | SessionError::Unreadable(_) => {
                Self::ours("tiller could not put the question to the printer.")
            }
        }
    }

    fn of_a_fetch(problem: &LinkError) -> Self {
        Self::ours(match problem {
            LinkError::NothingThere { .. } => NO_SUCH_FILE,
            LinkError::TimedOut(_) => "The printer's server took too long.",
            LinkError::TooLarge => "The file is too large to read here.",
            _ => "The printer's server did not hand the file over.",
        })
    }

    pub fn in_short(&self) -> &str {
        match self {
            Self::Ours(words) | Self::Theirs(words) => words,
        }
    }

    pub fn reply(&self, begun: &str) -> Reply {
        match self {
            Self::Ours(words) => Reply::refused(format!("{begun}{words}")),

            Self::Theirs(words) => Reply::refused(format!("{begun}The printer refused it."))
                .with(json!({"the_printer_says": bounded(words, LONGEST_REFUSAL)})),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PrintFile {
    pub bytes: u64,
    pub modified: f64,
    pub words: String,
}

#[derive(Clone)]
pub struct Reach(pub WeakEntity<Connection>);

impl Reach {
    pub fn look<T>(
        &self,
        look: impl FnOnce(&Session) -> T,
        cx: &mut AsyncApp,
    ) -> Result<T, Trouble> {
        self.0
            .read_with(cx, |connection, _| connection.read(look))
            .map_err(|_| Trouble::ours(UNREACHABLE))
    }

    pub async fn ask<C: Call>(&self, call: &C, cx: &mut AsyncApp) -> Result<C::Reply, Trouble>
    where
        C::Reply: Clone + Send + Sync + 'static,
    {
        self.0
            .update(cx, |connection, _| connection.ask(call))
            .map_err(|_| Trouble::ours(UNREACHABLE))?
            .map_err(|problem| Trouble::of_a_session(&problem))?
            .answer()
            .await
            .map_err(|problem| Trouble::of_a_call(&problem))
    }

    pub async fn list(&self, root: Root, cx: &mut AsyncApp) -> Result<Vec<ListedFile>, Trouble> {
        let call = ListFiles {
            root: Some(root.name().to_owned()),
        };

        self.ask(&call, cx).await
    }

    pub async fn print_file(&self, file: &str, cx: &mut AsyncApp) -> Result<PrintFile, Trouble> {
        let call = GetMetadata {
            filename: file.to_owned(),
        };
        let metadata = self.ask(&call, cx).await?;
        let details = &metadata.details;
        let time = details
            .estimated_time
            .and_then(|seconds| Duration::try_from_secs_f64(seconds).ok())
            .map(tiller_client::format::duration);

        let facts: Vec<_> = [details.filament_type.clone(), time]
            .into_iter()
            .flatten()
            .collect();

        Ok(PrintFile {
            bytes: metadata.size,
            modified: metadata.modified,
            words: facts.join(", "),
        })
    }

    pub async fn check(&self, file: &str, cx: &mut AsyncApp) -> Result<FileCheck, Trouble> {
        fits_a_root(file).map_err(Trouble::Ours)?;

        if !self.look(Session::checks_files, cx)? {
            return Err(Trouble::ours(NO_CHECKS));
        }

        let call = CheckFile {
            filename: file.to_owned(),
        };
        let executor = cx.background_executor().clone();
        let mut waited = Duration::ZERO;

        loop {
            let check = self.ask(&call, cx).await?;
            let is_done_soon = matches!(
                check.standing,
                CheckStanding::Running | CheckStanding::InLine
            );

            if !is_done_soon || waited >= CHECK_AWAITED_FOR {
                return Ok(check);
            }

            executor.timer(CHECK_LOOKED_UP_EVERY).await;
            waited += CHECK_LOOKED_UP_EVERY;
        }
    }

    pub async fn read(
        &self,
        root: Root,
        file: &str,
        from: u64,
        length: usize,
        cx: &mut AsyncApp,
    ) -> Result<Value, Trouble> {
        fits_a_root(file).map_err(Trouble::Ours)?;

        if !may_be_read(root, file) {
            return Err(Trouble::ours(
                "Only G-code files, and in config .cfg and .conf files, can be read.",
            ));
        }

        let size = self
            .list(root, cx)
            .await?
            .into_iter()
            .find(|listed| listed.path == file)
            .map(|listed| listed.size)
            .ok_or_else(|| Trouble::ours(NO_SUCH_FILE))?;
        let piece = match root {
            Root::Gcodes => self.piece_of_gcode(file, size, from, length, cx).await?,

            Root::Config => {
                let whole = self
                    .fetch(root, file, Errand::Whole, LARGEST_CONFIGURATION, cx)
                    .await?;
                let whole = foreign::clean_text(&String::from_utf8_lossy(&whole), &[]);

                Piece::of_a_text(&whole, from, length)
            }
        };

        if piece.text.is_empty() && from > 0 {
            return Err(Trouble::Ours(format!(
                "The file ends before byte {from}: it has {}.",
                piece.in_all
            )));
        }

        let next = piece.from + piece.length;

        Ok(json!({
            "file": file,
            "root": root.name(),
            "from_byte": piece.from,
            "bytes_in_all": piece.in_all,
            "next_byte": (next < piece.in_all).then_some(next),
            "text": piece.text
        }))
    }

    async fn piece_of_gcode(
        &self,
        file: &str,
        size: u64,
        from: u64,
        length: usize,
        cx: &mut AsyncApp,
    ) -> Result<Piece, Trouble> {
        if from >= size {
            return Ok(Piece {
                from,
                length: 0,
                in_all: size,
                text: String::new(),
            });
        }

        let begun = from.saturating_sub(LOOKED_BACK);
        let looked_back = usize::try_from(from - begun).unwrap_or_default();

        let errand = Errand::Part {
            from: begun,
            length: looked_back + length,
        };
        let read = self
            .fetch(Root::Gcodes, file, errand, looked_back + length, cx)
            .await?;
        let start = start_of_the_line(&read, looked_back, begun);

        let kept = whole_lines(&read[start..], begun + read.len() as u64 >= size);

        Ok(Piece {
            from: begun + start as u64,
            length: kept.len() as u64,
            in_all: size,
            text: String::from_utf8_lossy(kept).into_owned(),
        })
    }

    pub async fn write(
        &self,
        root: Root,
        path: &str,
        text: &str,
        cx: &mut AsyncApp,
    ) -> Result<(), Trouble> {
        let (kind, body) = form(root, path, text);

        self.send(
            "/server/files/upload".to_owned(),
            Errand::Hand { kind, body },
            LARGEST_ANSWER,
            cx,
        )
        .await
        .map(|_| ())
    }

    async fn fetch(
        &self,
        root: Root,
        file: &str,
        errand: Errand,
        largest: usize,
        cx: &mut AsyncApp,
    ) -> Result<Vec<u8>, Trouble> {
        let path = format!(
            "/server/files/{}/{}",
            root.name(),
            utf8_percent_encode(file, NOT_IN_A_PATH)
        );

        self.send(path, errand, largest, cx).await
    }

    async fn send(
        &self,
        path: String,
        errand: Errand,
        largest: usize,
        cx: &mut AsyncApp,
    ) -> Result<Vec<u8>, Trouble> {
        let path = if self.look(Session::needs_a_token, cx)? {
            match self.ask(&GetOneShotToken {}, cx).await {
                Ok(token) => with_token(&path, &token),
                Err(Trouble::Theirs(_)) => path,
                Err(trouble) => return Err(trouble),
            }
        } else {
            path
        };
        let (address, vouching, pass) = self
            .0
            .read_with(cx, |connection, _| {
                let (address, pass) = connection.is_answering_at();

                (address.clone(), connection.vouching(), pass)
            })
            .map_err(|_| Trouble::ours(UNREACHABLE))?;

        let fetch = Fetch::start(Wanted {
            address,
            vouching,
            path,
            largest,
            limit: FETCHED_WITHIN,
            pass,
            errand,
        });

        match fetch {
            Ok(fetch) => fetch.finish().await,
            Err(problem) => Err(problem),
        }
        .map_err(|problem| Trouble::of_a_fetch(&problem))
    }
}

struct Piece {
    from: u64,
    length: u64,
    in_all: u64,
    text: String,
}

impl Piece {
    fn of_a_text(text: &str, from: u64, length: usize) -> Self {
        let bytes = text.as_bytes();
        let from = usize::try_from(from).unwrap_or(usize::MAX).min(bytes.len());

        let start = if from == bytes.len() {
            from
        } else {
            start_of_the_line(bytes, from, 0)
        };
        let end = start.saturating_add(length).min(bytes.len());

        let kept = whole_lines(&bytes[start..end], end == bytes.len());

        Self {
            from: start as u64,
            length: kept.len() as u64,
            in_all: bytes.len() as u64,
            text: String::from_utf8_lossy(kept).into_owned(),
        }
    }
}

fn start_of_the_line(read: &[u8], wanted: usize, begun: u64) -> usize {
    let wanted = wanted.min(read.len());

    match read[..wanted].iter().rposition(|byte| *byte == b'\n') {
        Some(end_before) => end_before + 1,
        None if begun == 0 => 0,
        None => wanted,
    }
}

fn whole_lines(read: &[u8], is_the_end: bool) -> &[u8] {
    if is_the_end {
        return read;
    }

    read.iter()
        .rposition(|byte| *byte == b'\n')
        .map_or(read, |end| &read[..=end])
}

fn may_be_read(root: Root, file: &str) -> bool {
    let endings: &[&str] = match root {
        Root::Gcodes => &["gcode", "g", "gco"],
        Root::Config => &["cfg", "conf"],
    };

    file.rsplit_once('.')
        .is_some_and(|(_, ending)| endings.contains(&ending.to_ascii_lowercase().as_str()))
}

fn form(root: Root, path: &str, text: &str) -> (String, Vec<u8>) {
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
    let mut boundary = "tiller-assistant".to_owned();

    while text.contains(&boundary) {
        boundary.push('-');
    }

    let field = |name: &str, value: &str| {
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
        )
    };
    let folder = if folder.is_empty() {
        String::new()
    } else {
        field("path", folder)
    };
    let body = format!(
        "{}{folder}--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; \
         filename=\"{name}\"\r\nContent-Type: application/octet-stream\r\n\r\n{text}\r\n\
         --{boundary}--\r\n",
        field("root", root.name()),
    );

    (
        format!("multipart/form-data; boundary={boundary}"),
        body.into_bytes(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_piece_holds_whole_lines_and_leads_to_the_next() {
        let text = "one\ntwo\nthree\n";
        let first = Piece::of_a_text(text, 0, 9);

        let second = Piece::of_a_text(text, first.from + first.length, 9);
        let inside = Piece::of_a_text(text, 5, 4);

        assert_eq!((first.text.as_str(), first.length), ("one\ntwo\n", 8));
        assert_eq!((second.text.as_str(), second.length), ("three\n", 6));
        assert_eq!((inside.text.as_str(), inside.from), ("two\n", 4));
        assert_eq!(Piece::of_a_text(text, 99, 9).text, "");
    }

    #[test]
    fn a_file_is_handed_over_whatever_its_text_holds() {
        let (kind, body) = form(
            Root::Gcodes,
            "tests/a b.gcode",
            "; --tiller-assistant\nG28\n",
        );
        let body = String::from_utf8(body).unwrap();

        assert_eq!(kind, "multipart/form-data; boundary=tiller-assistant-");
        assert!(body.contains("name=\"path\"\r\n\r\ntests\r\n"));
        assert!(body.contains("filename=\"a b.gcode\""));
        assert!(body.ends_with("G28\n\r\n--tiller-assistant---\r\n"));
    }

    #[test]
    fn only_gcode_and_configuration_are_read() {
        assert!(may_be_read(Root::Gcodes, "a/B.GCODE"));
        assert!(may_be_read(Root::Config, "moonraker.conf"));
        assert!(!may_be_read(Root::Config, "backup.zip"));
        assert!(!may_be_read(Root::Gcodes, "printer.cfg"));
        assert!(!may_be_read(Root::Config, "secrets"));
    }
}
