use std::{io, thread, time::Duration};

use async_channel::{Receiver, Sender, bounded};
use futures_util::future::{Either, select};
use httparse::{EMPTY_HEADER, Response, Status};
use tokio::{
    io::{AsyncReadExt as _, AsyncWriteExt as _},
    runtime::Builder,
    time::timeout,
};

use crate::{
    Address, LinkError,
    connect::{Wire, refusal, wire},
    trust::Trust,
};

const THREAD_NAME: &str = "tiller-fetch";
const NAME: &str = concat!("tiller/", env!("CARGO_PKG_VERSION"));
const LARGEST_HEAD: usize = 16 * 1024;
const MOST_HEADERS: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wanted {
    pub address: Address,
    pub path: String,
    pub largest: usize,
    pub limit: Duration,
}

pub struct Fetch(Receiver<Result<Vec<u8>, LinkError>>);

struct Head {
    body_starts_at: usize,
    length: Option<usize>,
}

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
    let request = request(wanted)?;
    let broke = |source| LinkError::Unreachable {
        address: wanted.address.clone(),
        source,
    };

    let mut wire = wire(&wanted.address, trust, wanted.limit).await?;

    wire.write_all(request.as_bytes()).await.map_err(broke)?;
    wire.flush().await.map_err(broke)?;

    let (head, mut body) = read_the_head(&mut wire, wanted).await?;

    if head.length.is_some_and(|length| length > wanted.largest) {
        return Err(LinkError::TooLarge);
    }

    let mut piece = [0; 8 * 1024];

    while body.len() <= wanted.largest && head.length.is_none_or(|length| body.len() < length) {
        match wire.read(&mut piece).await {
            Ok(0) if head.length.is_none() => break,
            Ok(0) => return Err(LinkError::ServerLeft),
            Ok(read) => body.extend_from_slice(&piece[..read]),
            Err(source) => return Err(broke(source)),
        }
    }

    body.truncate(head.length.unwrap_or(usize::MAX));

    if body.len() > wanted.largest {
        return Err(LinkError::TooLarge);
    }

    Ok(body)
}

fn request(wanted: &Wanted) -> Result<String, LinkError> {
    let Wanted { address, path, .. } = wanted;

    if !path.starts_with('/') || !path.bytes().all(|byte| byte.is_ascii_graphic()) {
        return Err(nothing_there(wanted));
    }

    Ok(format!(
        "GET {}{path} HTTP/1.0\r\nHost: {}\r\nUser-Agent: {NAME}\r\nAccept: */*\r\n\
         Connection: close\r\n\r\n",
        address.prefix(),
        address.authority(),
    ))
}

async fn read_the_head(
    wire: &mut Box<dyn Wire>,
    wanted: &Wanted,
) -> Result<(Head, Vec<u8>), LinkError> {
    let mut read = Vec::new();
    let mut piece = [0; 4 * 1024];

    loop {
        match wire.read(&mut piece).await {
            Ok(0) => return Err(LinkError::NotAPrintersServer(wanted.address.clone())),
            Ok(length) => read.extend_from_slice(&piece[..length]),

            Err(source) if source.kind() == io::ErrorKind::UnexpectedEof => {
                return Err(LinkError::NotAPrintersServer(wanted.address.clone()));
            }

            Err(source) => {
                return Err(LinkError::Unreachable {
                    address: wanted.address.clone(),
                    source,
                });
            }
        }

        if let Some(head) = understand(&read, wanted)? {
            let body = read.split_off(head.body_starts_at);

            return Ok((head, body));
        }

        if read.len() > LARGEST_HEAD {
            return Err(LinkError::NotAPrintersServer(wanted.address.clone()));
        }
    }
}

fn understand(read: &[u8], wanted: &Wanted) -> Result<Option<Head>, LinkError> {
    let not_a_server = || LinkError::NotAPrintersServer(wanted.address.clone());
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

    match response.code {
        Some(200) => {}
        Some(404 | 410) => return Err(nothing_there(wanted)),

        status => {
            return Err(refusal(
                wanted.address.clone(),
                status.unwrap_or_default(),
                header("location"),
            ));
        }
    }

    if header("transfer-encoding").is_some() {
        return Err(not_a_server());
    }

    let length = header("content-length")
        .map(|length| length.trim().parse())
        .transpose()
        .map_err(|_| not_a_server())?;

    Ok(Some(Head {
        body_starts_at,
        length,
    }))
}

fn nothing_there(wanted: &Wanted) -> LinkError {
    LinkError::NothingThere {
        address: wanted.address.clone(),
        path: wanted.path.clone(),
    }
}

#[cfg(test)]
mod tests;
