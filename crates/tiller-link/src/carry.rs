mod cargo;
mod form;
mod landed;
mod pieces;

use std::{
    io,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    thread,
    time::Duration,
};

use async_channel::{Receiver, Sender, bounded};
use futures_util::future::{Either, select};
use tiller_client::{Text, words_of_a_refusal};
use tiller_protocol::Secret;
use tokio::{
    io::{AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _, split},
    runtime::Builder,
    time::timeout,
};

pub use self::pieces::Pieces;
use self::{cargo::Cargo, form::Form, landed::Landed};
use crate::{
    Address, LinkError, Vouching,
    connect::{Refusal, Wire, refusal, wire},
    fetch::{Head, beginning, beginning_http11, nothing_there, read_the_head},
    trust::Trust,
};

const THREAD_NAME: &str = "tiller-carry";
const PIECE: usize = 64 * 1024;
const LARGEST_ANSWER: usize = 64 * 1024;
const LARGEST_CHUNK_LINE: usize = 4 * 1024;
const MOST_TRAILERS: usize = 32;
const AFTER_A_BROKEN_PIPE: Duration = Duration::from_secs(2);

#[derive(Clone)]
pub struct Haul {
    pub address: Address,
    pub vouching: Vouching,
    pub path: String,
    pub pass: Option<Secret>,
    pub load: Load,
    pub silence: Duration,
    pub answers_within: Duration,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Load {
    Upload {
        file: PathBuf,
        name: String,
        fields: Vec<(&'static str, String)>,
    },
    Post {
        text: Text,
        name: String,
        fields: Vec<(&'static str, String)>,
    },
    Download {
        into: PathBuf,
    },
    Read {
        into: Pieces,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Answered {
    pub status: u16,
    pub body: Vec<u8>,
}

pub struct Carry {
    moved: Arc<AtomicU64>,
    whole: Arc<AtomicU64>,
    answered: Receiver<Result<Answered, LinkError>>,
}

struct Porter<'a> {
    haul: &'a Haul,
    moved: &'a AtomicU64,
    whole: &'a AtomicU64,
}

enum Landing {
    OnDisk(Landed),
    InHands(Pieces),
}

impl Carry {
    pub fn start(haul: Haul) -> Result<Self, LinkError> {
        let trust = Trust::vouched(&haul.vouching)?;
        let runtime = Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(LinkError::RuntimeNotStarted)?;
        let (answer, answered) = bounded(1);
        let moved = Arc::new(AtomicU64::new(0));
        let whole = Arc::new(AtomicU64::new(0));

        let (counted, measured) = (Arc::clone(&moved), Arc::clone(&whole));

        thread::Builder::new()
            .name(THREAD_NAME.to_owned())
            .spawn(move || {
                runtime.block_on(carry_while_wanted(
                    &haul,
                    &trust,
                    [&counted, &measured],
                    &answer,
                ));
                runtime.shutdown_background();
            })
            .map_err(LinkError::ThreadNotStarted)?;

        Ok(Self {
            moved,
            whole,
            answered,
        })
    }

    pub fn moved(&self) -> u64 {
        self.moved.load(Ordering::Relaxed)
    }

    pub fn whole(&self) -> Option<u64> {
        Some(self.whole.load(Ordering::Relaxed)).filter(|whole| *whole > 0)
    }

    pub async fn finish(&self) -> Result<(), LinkError> {
        self.answer().await.map(|_| ())
    }

    pub async fn answer(&self) -> Result<Answered, LinkError> {
        self.answered
            .recv()
            .await
            .unwrap_or_else(|_| Err(LinkError::ServerLeft))
    }
}

async fn carry_while_wanted(
    haul: &Haul,
    trust: &Trust,
    [moved, whole]: [&AtomicU64; 2],
    answer: &Sender<Result<Answered, LinkError>>,
) {
    let porter = Porter { haul, moved, whole };
    let carried = Box::pin(porter.carry(trust));
    let given_up = Box::pin(answer.closed());

    if let Either::Left((carried, _)) = select(carried, given_up).await {
        let _nobody_waits_any_more = answer.try_send(carried);
    }
}

impl Porter<'_> {
    async fn carry(&self, trust: &Trust) -> Result<Answered, LinkError> {
        match &self.haul.load {
            Load::Upload { file, name, fields } => {
                let form = Form::new(name, fields)?;

                self.upload(Cargo::on_disk(file)?, &form, trust).await
            }

            Load::Post { text, name, fields } => {
                let form = Form::new(name, fields)?;

                self.upload(Cargo::in_hands(text), &form, trust).await
            }

            Load::Download { into } => {
                self.download(|| Landed::begin(into).map(Landing::OnDisk), trust)
                    .await
            }

            Load::Read { into } => {
                self.download(|| Ok(Landing::InHands(into.clone())), trust)
                    .await
            }
        }
    }

    async fn wire(&self, trust: &Trust) -> Result<Box<dyn Wire>, LinkError> {
        self.within(
            self.haul.silence,
            wire(&self.haul.address, trust, self.haul.silence),
        )
        .await?
    }

    async fn upload(
        &self,
        mut cargo: Cargo<'_>,
        form: &Form,
        trust: &Trust,
    ) -> Result<Answered, LinkError> {
        let wants_every_answer = matches!(cargo, Cargo::InHands { .. });
        let head = beginning(
            &self.haul.address,
            "POST",
            &self.haul.path,
            &format!(
                "Content-Type: {}\r\nContent-Length: {}\r\n",
                form.kind(),
                form.length_around() + cargo.size()
            ),
            self.haul.pass.as_ref(),
        )?;

        let (mut reading, mut writing) = split(self.wire(trust).await?);
        let answer = Box::pin(read_the_head(&mut reading, &self.haul.address));
        let sent = Box::pin(async {
            self.write(&mut writing, head.as_bytes()).await?;
            self.write(&mut writing, form.before()).await?;
            self.write_the_cargo(&mut writing, &mut cargo).await?;
            self.write(&mut writing, form.after()).await
        });

        let (head, begun) = match select(answer, sent).await {
            Either::Left((answer, _)) => answer?,

            Either::Right((Ok(()), answer)) => {
                self.within(self.haul.answers_within, answer).await??
            }

            Either::Right((Err(broke @ LinkError::Unreachable { .. }), answer)) => {
                match timeout(AFTER_A_BROKEN_PIPE, answer).await {
                    Ok(Ok(refused)) => refused,
                    Ok(Err(_)) | Err(_) => return Err(broke),
                }
            }

            Either::Right((Err(problem), _)) => return Err(problem),
        };

        if wants_every_answer {
            Ok(Answered {
                status: head.status,
                body: self.body_of(&head, begun, &mut reading).await,
            })
        } else if head.is_success() {
            Ok(Answered {
                status: head.status,
                body: Vec::new(),
            })
        } else {
            Err(self.refused(&head, begun, &mut reading).await)
        }
    }

    async fn write_the_cargo(
        &self,
        wire: &mut (impl AsyncWrite + Unpin),
        cargo: &mut Cargo<'_>,
    ) -> Result<(), LinkError> {
        let mut piece = Vec::with_capacity(PIECE);

        while cargo.next(&mut piece)? {
            self.write(wire, &piece).await?;
            self.moved.fetch_add(piece.len() as u64, Ordering::Relaxed);
        }

        Ok(())
    }

    async fn download(
        &self,
        landing: impl FnOnce() -> Result<Landing, LinkError>,
        trust: &Trust,
    ) -> Result<Answered, LinkError> {
        let request = beginning_http11(
            &self.haul.address,
            "GET",
            &self.haul.path,
            "",
            self.haul.pass.as_ref(),
        )?;
        let mut wire = self.wire(trust).await?;

        self.write(&mut wire, request.as_bytes()).await?;

        let (head, begun) = self
            .within(
                self.haul.answers_within,
                read_the_head(&mut wire, &self.haul.address),
            )
            .await??;

        if !head.is_success() {
            return Err(self.refused(&head, begun, &mut wire).await);
        }

        let mut landed = landing()?;

        if head.is_chunked {
            self.whole.store(0, Ordering::Relaxed);
            self.download_chunked(&mut wire, begun, &mut landed).await?;
        } else {
            let mut left = head.length;

            self.whole
                .store(head.length.unwrap_or_default(), Ordering::Relaxed);

            let mut piece = vec![0; PIECE];

            self.land(&mut landed, &begun, &mut left).await?;

            while left != Some(0) {
                match self.read(&mut wire, &mut piece).await? {
                    0 if left.is_none() => break,
                    0 => return Err(LinkError::ServerLeft),

                    read => {
                        self.land(&mut landed, &piece[..read], &mut left).await?;
                    }
                }
            }
        }

        match landed {
            Landing::OnDisk(landed) => landed.finish()?,
            Landing::InHands(pieces) => pieces.are_all_there(),
        }

        Ok(Answered {
            status: head.status,
            body: Vec::new(),
        })
    }

    async fn download_chunked(
        &self,
        wire: &mut (impl AsyncRead + Unpin),
        mut pending: Vec<u8>,
        landed: &mut Landing,
    ) -> Result<(), LinkError> {
        let mut cursor = 0;
        let mut piece = vec![0; PIECE];

        loop {
            let line = self
                .read_chunk_line(wire, &mut pending, &mut cursor, &mut piece)
                .await?;
            let size = parse_chunk_size(&line)
                .ok_or_else(|| LinkError::NotAPrintersServer(self.haul.address.clone()))?;

            if size == 0 {
                for _ in 0..=MOST_TRAILERS {
                    let trailer = self
                        .read_chunk_line(wire, &mut pending, &mut cursor, &mut piece)
                        .await?;

                    if trailer.is_empty() {
                        return Ok(());
                    }
                }

                return Err(LinkError::NotAPrintersServer(self.haul.address.clone()));
            }

            let mut remaining = size;

            while remaining > 0 {
                if cursor == pending.len() {
                    pending.clear();
                    cursor = 0;

                    let read = self.read(wire, &mut piece).await?;

                    if read == 0 {
                        return Err(LinkError::ServerLeft);
                    }

                    pending.extend_from_slice(&piece[..read]);
                }

                let available = pending.len() - cursor;
                let take = usize::try_from(remaining)
                    .unwrap_or(usize::MAX)
                    .min(available);

                self.land(landed, &pending[cursor..cursor + take], &mut None)
                    .await?;
                cursor += take;
                remaining -= take as u64;
            }

            let after = self
                .read_chunk_line(wire, &mut pending, &mut cursor, &mut piece)
                .await?;

            if !after.is_empty() {
                return Err(LinkError::NotAPrintersServer(self.haul.address.clone()));
            }
        }
    }

    async fn read_chunk_line(
        &self,
        wire: &mut (impl AsyncRead + Unpin),
        pending: &mut Vec<u8>,
        cursor: &mut usize,
        piece: &mut [u8],
    ) -> Result<Vec<u8>, LinkError> {
        loop {
            if let Some(end) = pending[*cursor..]
                .windows(2)
                .position(|window| window == b"\r\n")
            {
                let line = pending[*cursor..*cursor + end].to_vec();

                *cursor += end + 2;

                if *cursor == pending.len() {
                    pending.clear();
                    *cursor = 0;
                }

                return Ok(line);
            }

            if pending.len() - *cursor > LARGEST_CHUNK_LINE {
                return Err(LinkError::NotAPrintersServer(self.haul.address.clone()));
            }

            if *cursor > 0 {
                pending.drain(..*cursor);
                *cursor = 0;
            }

            let read = self.read(wire, piece).await?;

            if read == 0 {
                return Err(LinkError::ServerLeft);
            }

            pending.extend_from_slice(&piece[..read]);
        }
    }

    async fn land(
        &self,
        landed: &mut Landing,
        piece: &[u8],
        left: &mut Option<u64>,
    ) -> Result<(), LinkError> {
        let within = usize::try_from(left.unwrap_or(u64::MAX)).unwrap_or(usize::MAX);
        let piece = &piece[..piece.len().min(within)];

        match landed {
            Landing::OnDisk(landed) => landed.take(piece)?,

            Landing::InHands(pieces) => {
                let _nobody_wants_the_rest = piece.is_empty() || pieces.hand_over(piece).await;
            }
        }

        *left = left.map(|left| left - piece.len() as u64);
        self.moved.fetch_add(piece.len() as u64, Ordering::Relaxed);
        Ok(())
    }

    async fn body_of(
        &self,
        head: &Head,
        mut body: Vec<u8>,
        wire: &mut (impl AsyncRead + Unpin),
    ) -> Vec<u8> {
        let is_complete = |body: &Vec<u8>| {
            head.length
                .is_some_and(|length| body.len() as u64 >= length)
                || body.len() >= LARGEST_ANSWER
        };
        let mut piece = [0; 4 * 1024];

        while !is_complete(&body) {
            match self.read(wire, &mut piece).await {
                Ok(0) | Err(_) => break,
                Ok(read) => body.extend_from_slice(&piece[..read]),
            }
        }

        body
    }

    async fn refused(
        &self,
        head: &Head,
        begun: Vec<u8>,
        wire: &mut (impl AsyncRead + Unpin),
    ) -> LinkError {
        let body = self.body_of(head, begun, wire).await;
        let address = self.haul.address.clone();

        match words_of_a_refusal(&body) {
            Some(words) if head.status != 401 => LinkError::RefusedInWords { address, words },

            _ if matches!(head.status, 404 | 410) => nothing_there(&address, &self.haul.path),

            _ => refusal(
                address,
                &Refusal {
                    status: head.status,
                    location: head.location.as_deref(),
                    is_from_cloudflare: head.is_from_cloudflare,
                    body: &body,
                },
            ),
        }
    }

    async fn write(
        &self,
        wire: &mut (impl AsyncWrite + Unpin),
        bytes: &[u8],
    ) -> Result<(), LinkError> {
        let written = async {
            wire.write_all(bytes).await?;
            wire.flush().await
        };

        self.within(self.haul.silence, written)
            .await?
            .map_err(|source| self.broke(source))
    }

    async fn read(
        &self,
        wire: &mut (impl AsyncRead + Unpin),
        piece: &mut [u8],
    ) -> Result<usize, LinkError> {
        self.within(self.haul.silence, wire.read(piece))
            .await?
            .map_err(|source| self.broke(source))
    }

    async fn within<T>(
        &self,
        limit: Duration,
        doing: impl Future<Output = T>,
    ) -> Result<T, LinkError> {
        timeout(limit, doing)
            .await
            .map_err(|_| LinkError::TimedOut(self.haul.address.clone()))
    }

    fn broke(&self, source: io::Error) -> LinkError {
        LinkError::Unreachable {
            address: self.haul.address.clone(),
            source,
        }
    }
}

fn parse_chunk_size(line: &[u8]) -> Option<u64> {
    let text = str::from_utf8(line).ok()?;
    let hex = text.split(';').next()?.trim();

    if hex.is_empty() {
        return None;
    }

    u64::from_str_radix(hex, 16).ok()
}

#[cfg(test)]
mod tests;
