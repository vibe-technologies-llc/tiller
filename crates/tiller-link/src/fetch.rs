use std::{io, thread, time::Duration};

use async_channel::{Receiver, Sender, bounded};
use futures_util::future::{Either, select};
use httparse::{EMPTY_HEADER, Response, Status};
use tiller_client::Post;
use tiller_protocol::Secret;
use tokio::{
    io::{AsyncRead, AsyncReadExt as _, AsyncWriteExt as _},
    runtime::Builder,
    time::timeout,
};

use crate::{
    Address, LinkError, Vouching,
    connect::{Refusal, SIGN_OF_CLOUDFLARE, refusal, wire},
    trust::Trust,
};

const THREAD_NAME: &str = "tiller-fetch";
pub const USER_AGENT: &str = concat!("tiller/", env!("CARGO_PKG_VERSION"));
const LARGEST_HEAD: usize = 16 * 1024;
const MOST_HEADERS: usize = 64;
const PACKED_PREFIX: &str = "/tiller/files/packed/";

pub const OK: u16 = 200;
pub const CREATED: u16 = 201;
const PARTIAL: u16 = 206;

#[derive(Clone)]
pub struct Wanted {
    pub address: Address,
    pub vouching: Vouching,
    pub path: String,
    pub largest: usize,
    pub limit: Duration,
    pub pass: Option<Secret>,
    pub errand: Errand,
}

#[derive(Clone)]
pub enum Errand {
    Whole,
    Part { from: u64, length: usize },
    Hand { kind: String, body: Vec<u8> },
    Remove,
}

pub struct Fetch(Receiver<Result<Vec<u8>, LinkError>>);

impl From<&Post> for Errand {
    fn from(post: &Post) -> Self {
        Self::Hand {
            kind: post.kind.to_owned(),
            body: post.body.clone().into_bytes(),
        }
    }
}

impl Fetch {
    pub fn start(wanted: Wanted) -> Result<Self, LinkError> {
        let trust = Trust::vouched(&wanted.vouching)?;
        let runtime = Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(LinkError::RuntimeNotStarted)?;
        let (answer, answered) = bounded(1);

        thread::Builder::new()
            .name(THREAD_NAME.to_owned())
            .spawn(move || {
                runtime.block_on(fetch_while_wanted(&wanted, &trust, &answer));
                runtime.shutdown_background();
            })
            .map_err(LinkError::ThreadNotStarted)?;

        Ok(Self(answered))
    }

    pub async fn finish(self) -> Result<Vec<u8>, LinkError> {
        self.0
            .recv()
            .await
            .unwrap_or_else(|_| Err(LinkError::ServerLeft))
    }
}

async fn fetch_while_wanted(
    wanted: &Wanted,
    trust: &Trust,
    answer: &Sender<Result<Vec<u8>, LinkError>>,
) {
    let fetched = Box::pin(fetch(wanted, trust));
    let given_up = Box::pin(answer.closed());

    if let Either::Left((found, _)) = select(fetched, given_up).await {
        let _nobody_waits_any_more = answer.try_send(found);
    }
}

async fn fetch(wanted: &Wanted, trust: &Trust) -> Result<Vec<u8>, LinkError> {
    timeout(wanted.limit, ask(wanted, trust))
        .await
        .unwrap_or_else(|_| Err(LinkError::TimedOut(wanted.address.clone())))
}

async fn ask(wanted: &Wanted, trust: &Trust) -> Result<Vec<u8>, LinkError> {
    let Wanted {
        address,
        vouching: _,
        path,
        largest,
        limit,
        pass,
        errand,
    } = wanted;

    let answered = exchange(
        &Request {
            address,
            path,
            pass: pass.as_ref(),
            errand,
            largest: *largest,
            limit: *limit,
        },
        trust,
    )
    .await?;

    match (answered.status, errand) {
        (OK, _) | (PARTIAL, Errand::Part { .. }) | (CREATED, Errand::Hand { .. }) => {
            Ok(answered.body)
        }

        (404 | 410, _) => Err(nothing_there(address, path)),
        _ => Err(answered.refusal(address)),
    }
}

pub struct Request<'a> {
    pub address: &'a Address,
    pub path: &'a str,
    pub pass: Option<&'a Secret>,
    pub errand: &'a Errand,
    pub largest: usize,
    pub limit: Duration,
}

pub struct Answered {
    pub status: u16,
    pub location: Option<String>,
    is_from_cloudflare: bool,
    pub body: Vec<u8>,
}

pub struct Head {
    pub status: u16,
    pub location: Option<String>,
    pub is_from_cloudflare: bool,
    pub is_chunked: bool,
    body_starts_at: usize,
    pub length: Option<u64>,
    pub kind: Option<String>,
}

impl Head {
    pub fn is_success(&self) -> bool {
        matches!(self.status, OK | CREATED)
    }
}

struct Portion {
    before: u64,
    most: usize,
    left: Option<u64>,
    kept: Vec<u8>,
}

pub async fn exchange(asked: &Request<'_>, trust: &Trust) -> Result<Answered, LinkError> {
    let request = asked.written()?;
    let broke = |source| LinkError::Unreachable {
        address: asked.address.clone(),
        source,
    };

    let mut wire = wire(asked.address, trust, asked.limit).await?;

    wire.write_all(&request).await.map_err(broke)?;
    wire.flush().await.map_err(broke)?;

    let (head, begun) = read_the_head(&mut wire, asked.address).await?;

    if (head.is_success() || head.status == PARTIAL) && head.is_chunked {
        return Err(LinkError::NotAPrintersServer(asked.address.clone()));
    }

    let mut portion = Portion::of(asked, &head)?;
    let mut piece = [0; 8 * 1024];

    portion.take(&begun);

    while !portion.is_complete() {
        match wire.read(&mut piece).await {
            Ok(0) if head.length.is_none() => break,
            Ok(0) => return Err(LinkError::ServerLeft),
            Ok(read) => portion.take(&piece[..read]),
            Err(source) => return Err(broke(source)),
        }
    }

    if portion.kept.len() > asked.largest {
        return Err(LinkError::TooLarge);
    }

    Ok(Answered {
        status: head.status,
        location: head.location,
        is_from_cloudflare: head.is_from_cloudflare,
        body: portion.kept,
    })
}

impl Portion {
    fn of(asked: &Request<'_>, head: &Head) -> Result<Self, LinkError> {
        let (before, most) = match (asked.errand, head.status) {
            (Errand::Part { length, .. }, PARTIAL) => (0, *length),
            (Errand::Part { from, length }, OK) => (*from, *length),

            _ => {
                let is_too_long = head
                    .length
                    .is_some_and(|length| length > asked.largest as u64);

                if is_too_long {
                    return Err(LinkError::TooLarge);
                }

                (0, asked.largest.saturating_add(1))
            }
        };

        Ok(Self {
            before,
            most,
            left: head.length,
            kept: Vec::new(),
        })
    }

    fn take(&mut self, piece: &[u8]) {
        let within = usize::try_from(self.left.unwrap_or(u64::MAX)).unwrap_or(usize::MAX);
        let piece = &piece[..piece.len().min(within)];
        let passed_over = usize::try_from(self.before)
            .unwrap_or(usize::MAX)
            .min(piece.len());
        let room = self.most - self.kept.len();

        self.left = self.left.map(|left| left - piece.len() as u64);
        self.before -= passed_over as u64;
        self.kept
            .extend(piece[passed_over..].iter().take(room).copied());
    }

    fn is_complete(&self) -> bool {
        self.left == Some(0) || self.kept.len() >= self.most
    }
}

impl Answered {
    pub fn refusal(&self, address: &Address) -> LinkError {
        refusal(
            address.clone(),
            &Refusal {
                status: self.status,
                location: self.location.as_deref(),
                is_from_cloudflare: self.is_from_cloudflare,
                body: &self.body,
            },
        )
    }
}

impl Request<'_> {
    fn written(&self) -> Result<Vec<u8>, LinkError> {
        let (address, path) = (self.address, self.path);
        let is_fit = |text: &str| text.bytes().all(|byte| matches!(byte, b' '..=b'~'));

        let (method, own_heads, body) = match self.errand {
            Errand::Whole => ("GET", String::new(), &[][..]),
            Errand::Remove => ("DELETE", String::new(), &[][..]),

            Errand::Part { from, length } => {
                let last = from.saturating_add(*length as u64).saturating_sub(1);

                ("GET", format!("Range: bytes={from}-{last}\r\n"), &[][..])
            }

            Errand::Hand { kind, .. } if !is_fit(kind) => return Err(nothing_there(address, path)),

            Errand::Hand { kind, body } => (
                "POST",
                format!("Content-Type: {kind}\r\nContent-Length: {}\r\n", body.len()),
                body.as_slice(),
            ),
        };

        let written = beginning(address, method, path, &own_heads, self.pass)?;

        Ok([written.as_bytes(), body].concat())
    }
}

pub fn is_fit_for_a_request(path: &str) -> bool {
    path.starts_with('/') && path.bytes().all(|byte| byte.is_ascii_graphic())
}

pub fn beginning(
    address: &Address,
    method: &str,
    path: &str,
    own_heads: &str,
    pass: Option<&Secret>,
) -> Result<String, LinkError> {
    beginning_with_version("HTTP/1.0", address, method, path, own_heads, pass)
}

pub fn beginning_http11(
    address: &Address,
    method: &str,
    path: &str,
    own_heads: &str,
    pass: Option<&Secret>,
) -> Result<String, LinkError> {
    beginning_with_version("HTTP/1.1", address, method, path, own_heads, pass)
}

fn beginning_with_version(
    version: &str,
    address: &Address,
    method: &str,
    path: &str,
    own_heads: &str,
    pass: Option<&Secret>,
) -> Result<String, LinkError> {
    if !is_fit_for_a_request(path) {
        return Err(nothing_there(address, path));
    }

    let mut written = format!(
        "{method} {}{path} {version}\r\nHost: {}\r\nUser-Agent: {USER_AGENT}\r\nAccept: */*\r\n\
         {own_heads}Connection: close\r\n",
        address.prefix(),
        address.authority(),
    );

    if let Some((name, value)) = pass.map(crate::connect::pass_header) {
        written.push_str(name);
        written.push_str(": ");
        written.push_str(&value);
        written.push_str("\r\n");
    }

    written.push_str("\r\n");
    Ok(written)
}

pub async fn read_the_head(
    wire: &mut (impl AsyncRead + Unpin),
    address: &Address,
) -> Result<(Head, Vec<u8>), LinkError> {
    let mut read = Vec::new();
    let mut piece = [0; 4 * 1024];

    loop {
        match wire.read(&mut piece).await {
            Ok(0) => return Err(LinkError::NotAPrintersServer(address.clone())),
            Ok(length) => read.extend_from_slice(&piece[..length]),

            Err(source) if source.kind() == io::ErrorKind::UnexpectedEof => {
                return Err(LinkError::NotAPrintersServer(address.clone()));
            }

            Err(source) => {
                return Err(LinkError::Unreachable {
                    address: address.clone(),
                    source,
                });
            }
        }

        if let Some(head) = understand(&read, address)? {
            let body = read.split_off(head.body_starts_at);

            return Ok((head, body));
        }

        if read.len() > LARGEST_HEAD {
            return Err(LinkError::NotAPrintersServer(address.clone()));
        }
    }
}

fn understand(read: &[u8], address: &Address) -> Result<Option<Head>, LinkError> {
    let not_a_server = || LinkError::NotAPrintersServer(address.clone());
    let mut headers = [EMPTY_HEADER; MOST_HEADERS];

    let mut response = Response::new(&mut headers);

    let Status::Complete(body_starts_at) = response.parse(read).map_err(|_| not_a_server())? else {
        return Ok(None);
    };
    let header = |name: &str| {
        response
            .headers
            .iter()
            .find(|header| header.name.eq_ignore_ascii_case(name))
            .and_then(|header| str::from_utf8(header.value).ok())
    };

    let status = response.code.unwrap_or_default();
    let is_chunked = match header("transfer-encoding") {
        Some(encoding) if encoding.trim().eq_ignore_ascii_case("chunked") => true,
        Some(_) if matches!(status, OK | CREATED | PARTIAL) => return Err(not_a_server()),
        None | Some(_) => false,
    };

    let length = header("content-length")
        .map(|length| length.trim().parse())
        .transpose()
        .map_err(|_| not_a_server())?;

    Ok(Some(Head {
        status,
        location: header("location").map(str::to_owned),
        is_from_cloudflare: header(SIGN_OF_CLOUDFLARE).is_some(),
        is_chunked,
        body_starts_at,
        length,
        kind: header("content-type").map(str::to_owned),
    }))
}

pub fn nothing_there(address: &Address, path: &str) -> LinkError {
    let path = path.split_once('?').map_or(path, |(before, _)| before);
    let path = if path.starts_with(PACKED_PREFIX) {
        "/tiller/files/packed"
    } else {
        path
    };

    LinkError::NothingThere {
        address: address.clone(),
        path: path.to_owned(),
    }
}

#[cfg(test)]
mod tests;
