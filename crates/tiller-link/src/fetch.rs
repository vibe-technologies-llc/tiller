use std::{io, thread, time::Duration};

use async_channel::{Receiver, Sender, bounded};
use futures_util::future::{Either, select};
use httparse::{EMPTY_HEADER, Response, Status};
use tiller_client::Post;
use tiller_protocol::Secret;
use tokio::{
    io::{AsyncReadExt as _, AsyncWriteExt as _},
    runtime::Builder,
    time::timeout,
};

use crate::{
    Address, LinkError,
    connect::{Refusal, SIGN_OF_CLOUDFLARE, Wire, refusal, wire},
    trust::Trust,
};

const THREAD_NAME: &str = "tiller-fetch";
pub const USER_AGENT: &str = concat!("tiller/", env!("CARGO_PKG_VERSION"));
const LARGEST_HEAD: usize = 16 * 1024;
const MOST_HEADERS: usize = 64;

#[derive(Clone, Debug)]
pub struct Wanted {
    pub address: Address,
    pub path: String,
    pub largest: usize,
    pub limit: Duration,
    pub pass: Option<Secret>,
}

pub struct Fetch(Receiver<Result<Vec<u8>, LinkError>>);

impl Fetch {
    pub fn start(wanted: Wanted) -> Result<Self, LinkError> {
        let trust = Trust::in_public_authorities()?;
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
        path,
        largest,
        limit,
        pass,
    } = wanted;

    let answered = exchange(
        &Request {
            address,
            path,
            pass: pass.as_ref(),
            post: None,
            largest: *largest,
            limit: *limit,
        },
        trust,
    )
    .await?;

    match answered.status {
        200 => Ok(answered.body),
        404 | 410 => Err(nothing_there(address, path)),
        _ => Err(answered.refusal(address)),
    }
}

pub struct Request<'a> {
    pub address: &'a Address,
    pub path: &'a str,
    pub pass: Option<&'a Secret>,
    pub post: Option<&'a Post>,
    pub largest: usize,
    pub limit: Duration,
}

pub struct Answered {
    pub status: u16,
    location: Option<String>,
    is_from_cloudflare: bool,
    pub body: Vec<u8>,
}

struct Head {
    status: u16,
    location: Option<String>,
    is_from_cloudflare: bool,
    body_starts_at: usize,
    length: Option<usize>,
}

pub async fn exchange(asked: &Request<'_>, trust: &Trust) -> Result<Answered, LinkError> {
    let request = asked.written()?;
    let broke = |source| LinkError::Unreachable {
        address: asked.address.clone(),
        source,
    };

    let mut wire = wire(asked.address, trust, asked.limit).await?;

    wire.write_all(request.as_bytes()).await.map_err(broke)?;
    wire.flush().await.map_err(broke)?;

    let (head, mut body) = read_the_head(&mut wire, asked.address).await?;

    if head.length.is_some_and(|length| length > asked.largest) {
        return Err(LinkError::TooLarge);
    }

    let mut piece = [0; 8 * 1024];

    while body.len() <= asked.largest && head.length.is_none_or(|length| body.len() < length) {
        match wire.read(&mut piece).await {
            Ok(0) if head.length.is_none() => break,
            Ok(0) => return Err(LinkError::ServerLeft),
            Ok(read) => body.extend_from_slice(&piece[..read]),
            Err(source) => return Err(broke(source)),
        }
    }

    body.truncate(head.length.unwrap_or(usize::MAX));

    if body.len() > asked.largest {
        return Err(LinkError::TooLarge);
    }

    Ok(Answered {
        status: head.status,
        location: head.location,
        is_from_cloudflare: head.is_from_cloudflare,
        body,
    })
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
    fn written(&self) -> Result<String, LinkError> {
        let (address, path) = (self.address, self.path);

        if !path.starts_with('/') || !path.bytes().all(|byte| byte.is_ascii_graphic()) {
            return Err(nothing_there(address, path));
        }

        let method = if self.post.is_some() { "POST" } else { "GET" };
        let mut written = format!(
            "{method} {}{path} HTTP/1.0\r\nHost: {}\r\nUser-Agent: {USER_AGENT}\r\nAccept: */*\r\n\
             Connection: close\r\n",
            address.prefix(),
            address.authority(),
        );

        if let Some(pass) = self.pass {
            written.push_str("Authorization: Bearer ");
            written.push_str(pass.reveal());
            written.push_str("\r\n");
        }

        let Some(post) = self.post else {
            written.push_str("\r\n");

            return Ok(written);
        };

        let content = format!(
            "Content-Type: {}\r\nContent-Length: {}\r\n\r\n{}",
            post.kind,
            post.body.len(),
            post.body
        );

        Ok(written + &content)
    }
}

async fn read_the_head(
    wire: &mut Box<dyn Wire>,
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

    if status == 200 && header("transfer-encoding").is_some() {
        return Err(not_a_server());
    }

    let length = header("content-length")
        .map(|length| length.trim().parse())
        .transpose()
        .map_err(|_| not_a_server())?;

    Ok(Some(Head {
        status,
        location: header("location").map(str::to_owned),
        is_from_cloudflare: header(SIGN_OF_CLOUDFLARE).is_some(),
        body_starts_at,
        length,
    }))
}

fn nothing_there(address: &Address, path: &str) -> LinkError {
    LinkError::NothingThere {
        address: address.clone(),
        path: path.to_owned(),
    }
}

#[cfg(test)]
mod tests;
