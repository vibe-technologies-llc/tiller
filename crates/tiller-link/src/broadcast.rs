mod parts;

use std::{ops::ControlFlow, thread, time::Duration};

use async_channel::{Receiver, Sender, bounded};
use futures_util::{
    FutureExt as _, StreamExt as _,
    future::{Either, select},
};
use tiller_protocol::Secret;
use tokio::{
    io::{AsyncReadExt as _, AsyncWriteExt as _},
    runtime::Builder,
    task::yield_now,
    time::timeout,
};
use tokio_tungstenite::tungstenite::Message;

pub use self::parts::Parts;
use crate::{
    Address, LinkError, Vouching,
    connect::{Refusal, Socket, Wire, connect_to_a_camera, refusal, wire},
    fetch::{Head, beginning, nothing_there, read_the_head},
    trust::Trust,
};

const THREAD_NAME: &str = "tiller-camera";
const READ_AT_ONCE: usize = 64 * 1024;
const MOST_BEFORE_SHOWING: usize = 8;
const LARGEST_REFUSAL: usize = 16 * 1024;

#[derive(Clone)]
pub struct Followed {
    pub address: Address,
    pub vouching: Vouching,
    pub path: String,
    pub pass: Option<Secret>,
    pub kind: BroadcastKind,
    pub largest: usize,
    pub first_within: Duration,
    pub silence: Duration,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BroadcastKind {
    Pictures,
    Video,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Piece {
    Picture(Vec<u8>),
    Words(String),
    Video(Vec<u8>),
}

pub trait Audience: Send + 'static {
    fn take(&mut self, piece: Piece) -> ControlFlow<()>;

    fn is_up_to_date(&mut self) -> ControlFlow<()>;

    fn is_over(&mut self, why: LinkError);
}

pub struct Broadcast {
    _ends_when_dropped: Receiver<()>,
}

enum Source {
    Pictures {
        wire: Box<dyn Wire>,
        parts: Parts,
        read: Box<[u8]>,
    },
    Video(Box<Socket>),
}

impl Broadcast {
    pub fn follow(followed: Followed, mut audience: impl Audience) -> Result<Self, LinkError> {
        let trust = Trust::vouched(&followed.vouching)?;
        let runtime = Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(LinkError::RuntimeNotStarted)?;
        let (wanted, held) = bounded(1);

        thread::Builder::new()
            .name(THREAD_NAME.to_owned())
            .spawn(move || {
                runtime.block_on(show_while_wanted(&followed, &trust, &wanted, &mut audience));
                runtime.shutdown_background();
            })
            .map_err(LinkError::ThreadNotStarted)?;

        Ok(Self {
            _ends_when_dropped: held,
        })
    }
}

async fn show_while_wanted(
    followed: &Followed,
    trust: &Trust,
    wanted: &Sender<()>,
    audience: &mut impl Audience,
) {
    let ended = {
        let shown = Box::pin(show(followed, trust, audience));
        let given_up = Box::pin(wanted.closed());

        match select(shown, given_up).await {
            Either::Left((ended, _)) => ended,
            Either::Right(_) => return,
        }
    };

    if let Err(why) = ended {
        audience.is_over(why);
    }
}

async fn show(
    followed: &Followed,
    trust: &Trust,
    audience: &mut impl Audience,
) -> Result<(), LinkError> {
    let mut source = timeout(followed.first_within, Source::open(followed, trust))
        .await
        .unwrap_or_else(|_| Err(LinkError::TimedOut(followed.address.clone())))?;
    let mut patience = followed.first_within;
    let mut not_shown = 0;

    loop {
        let next = if not_shown == 0 {
            Some(
                timeout(patience, source.next())
                    .await
                    .unwrap_or(Err(LinkError::Silent)),
            )
        } else if not_shown < MOST_BEFORE_SHOWING {
            yield_now().await;
            source.next().now_or_never()
        } else {
            None
        };

        let goes_on = if let Some(piece) = next {
            patience = followed.silence;
            not_shown += 1;
            audience.take(piece?)
        } else {
            not_shown = 0;
            audience.is_up_to_date()
        };

        if goes_on.is_break() {
            return Ok(());
        }
    }
}

impl Source {
    async fn open(followed: &Followed, trust: &Trust) -> Result<Self, LinkError> {
        match followed.kind {
            BroadcastKind::Pictures => Self::open_pictures(followed, trust).await,

            BroadcastKind::Video => connect_to_a_camera(followed, trust)
                .await
                .map(|socket| Self::Video(Box::new(socket))),
        }
    }

    async fn open_pictures(followed: &Followed, trust: &Trust) -> Result<Self, LinkError> {
        let Followed {
            address,
            path,
            pass,
            largest,
            first_within,
            ..
        } = followed;

        let request = beginning(address, "GET", path, "", pass.as_ref())?;
        let broke = |source| LinkError::Unreachable {
            address: address.clone(),
            source,
        };

        let mut wire = wire(address, trust, *first_within).await?;

        wire.write_all(request.as_bytes()).await.map_err(broke)?;
        wire.flush().await.map_err(broke)?;

        let (head, begun) = read_the_head(&mut wire, address).await?;

        if head.status != 200 {
            return Err(why_not(followed, &head, &mut wire, begun).await);
        }

        let mut parts = head
            .kind
            .as_deref()
            .and_then(|kind| Parts::announced_in(kind, *largest))
            .ok_or_else(|| LinkError::NoPictures(address.clone()))?;

        parts.take(&begun);

        Ok(Self::Pictures {
            wire,
            parts,
            read: vec![0; READ_AT_ONCE].into(),
        })
    }

    async fn next(&mut self) -> Result<Piece, LinkError> {
        match self {
            Self::Pictures { wire, parts, read } => loop {
                if let Some(picture) = parts.next_picture()? {
                    return Ok(Piece::Picture(picture));
                }

                match wire.read(read).await {
                    Ok(0) | Err(_) => return Err(LinkError::ServerLeft),
                    Ok(length) => parts.take(&read[..length]),
                }
            },

            Self::Video(socket) => loop {
                match socket.next().await {
                    Some(Ok(Message::Binary(piece))) => return Ok(Piece::Video(piece.into())),

                    Some(Ok(Message::Text(words))) => {
                        return Ok(Piece::Words(words.as_str().to_owned()));
                    }

                    Some(Ok(Message::Close(_))) | None => return Err(LinkError::ServerLeft),
                    Some(Ok(_)) => {}
                    Some(Err(error)) => return Err(LinkError::Broken(Box::new(error))),
                }
            },
        }
    }
}

async fn why_not(
    followed: &Followed,
    head: &Head,
    wire: &mut Box<dyn Wire>,
    mut body: Vec<u8>,
) -> LinkError {
    let Followed { address, path, .. } = followed;

    if matches!(head.status, 404 | 410) {
        return nothing_there(address, path);
    }

    let most = (LARGEST_REFUSAL as u64).min(head.length.unwrap_or(u64::MAX));
    let left = most.saturating_sub(body.len() as u64);
    let _what_came_of_it_is_enough = wire.take(left).read_to_end(&mut body).await;

    refusal(
        address.clone(),
        &Refusal {
            status: head.status,
            location: head.location.as_deref(),
            is_from_cloudflare: head.is_from_cloudflare,
            body: &body,
        },
    )
}

#[cfg(test)]
mod tests;
