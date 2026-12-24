use std::{cell::RefCell, future::pending, pin::pin, time::Duration};

use futures_util::{
    SinkExt as _, StreamExt as _,
    stream::{SplitSink, SplitStream},
};
use tiller_client::SessionError;
use tiller_protocol::IncomingError;
use tokio::{
    io::{AsyncRead, AsyncWrite},
    select,
    task::yield_now,
    time::{Instant, sleep, sleep_until, timeout, timeout_at},
};
use tokio_tungstenite::{
    WebSocketStream,
    tungstenite::{Error as SocketError, Message, error::ProtocolError},
};

use crate::{Address, LinkError, Timing, roads::Opened, shared::Shared, vigil::Vigil};

const LONGEST_NAP: Duration = Duration::from_secs(5);

pub enum Parting<S> {
    Lost(LinkError),
    Relieved {
        old: Box<WebSocketStream<S>>,
        by: Box<Opened>,
    },
}

pub async fn talk_until_relieved<S>(
    shared: &Shared,
    socket: WebSocketStream<S>,
    address: &Address,
    timing: &Timing,
    relief: impl Future<Output = Opened>,
) -> Parting<S>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let vigil = RefCell::new(Vigil::new(timing.clone(), Instant::now()));
    let (mut sink, mut stream) = socket.split();

    let relieved = select! {
        problem = listen(shared, &mut stream, &vigil, address) => Err(problem),
        relieved = write(shared, &mut sink, &vigil, timing.silence, relief) => relieved,
        problem = give_up_a_slow_farewell(shared, timing.farewell) => Err(problem),
    };

    match relieved {
        Err(problem) => Parting::Lost(problem),

        Ok(by) => match sink.reunite(stream) {
            Ok(old) => Parting::Relieved {
                old: Box::new(old),
                by: Box::new(by),
            },
            Err(_) => Parting::Lost(LinkError::ServerLeft),
        },
    }
}

async fn listen<S>(
    shared: &Shared,
    stream: &mut SplitStream<WebSocketStream<S>>,
    vigil: &RefCell<Vigil>,
    address: &Address,
) -> LinkError
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let mut has_understood = false;

    loop {
        let nap = shared.keep_time().unwrap_or(LONGEST_NAP).min(LONGEST_NAP);
        let now = Instant::now();
        let answer_by = vigil.borrow().answer_by();

        if answer_by <= now {
            return LinkError::Silent;
        }

        let message = select! {
            message = timeout_at(answer_by.min(now + nap), stream.next()) => message,

            () = shared.doubted() => {
                vigil.borrow_mut().doubted(Instant::now());
                shared.wake_the_writer();
                continue;
            }
        };

        let message = match message {
            Ok(Some(Ok(message))) => message,
            Ok(Some(Err(error))) => return lost(error),
            Ok(None) => return LinkError::ServerLeft,
            Err(_) => continue,
        };

        vigil.borrow_mut().heard(Instant::now());

        if let Message::Text(text) = message {
            match shared.received(&text) {
                Err(SessionError::Unreadable(IncomingError::Malformed(_))) if !has_understood => {
                    return LinkError::NotAPrintersServer(address.clone());
                }

                Ok(Some(stranger)) => {
                    return LinkError::AnotherPrinter {
                        address: address.clone(),
                        stranger: Box::new(stranger),
                    };
                }

                _ => has_understood = true,
            }
        }

        yield_now().await;
    }
}

async fn write<S>(
    shared: &Shared,
    sink: &mut SplitSink<WebSocketStream<S>, Message>,
    vigil: &RefCell<Vigil>,
    limit: Duration,
    relief: impl Future<Output = Opened>,
) -> Result<Opened, LinkError>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let mut send = async |message| match timeout(limit, sink.send(message)).await {
        Ok(sent) => sent.map_err(lost),
        Err(_) => Err(LinkError::NotReading),
    };

    let mut relief = pin!(relief);
    let mut relieved_by: Option<Opened> = None;

    loop {
        let is_the_last_round = shared.is_closing();

        while let Some(frame) = shared.next_frame() {
            send(Message::text(frame)).await?;
        }

        if is_the_last_round {
            return match send(Message::Close(None)).await {
                Ok(()) => pending().await,
                Err(problem) => Err(problem),
            };
        }

        if let Some(by) = &relieved_by
            && shared.change_over_if_all_is_said(by.place, by.showing, &by.identity)?
            && let Some(by) = relieved_by.take()
        {
            return Ok(by);
        }

        let now = Instant::now();
        let ping_at = vigil.borrow().ping_at();

        if ping_at <= now {
            vigil.borrow_mut().pinged(now);

            send(Message::Ping(Vec::new().into())).await?;

            continue;
        }

        select! {
            () = shared.something_to_write() => {}
            () = sleep_until(ping_at) => {}
            () = shared.closing() => {}
            opened = &mut relief, if relieved_by.is_none() => relieved_by = Some(opened),
        }
    }
}

async fn give_up_a_slow_farewell(shared: &Shared, limit: Duration) -> LinkError {
    shared.closing().await;
    sleep(limit).await;

    LinkError::ServerLeft
}

fn lost(error: SocketError) -> LinkError {
    match error {
        SocketError::ConnectionClosed
        | SocketError::AlreadyClosed
        | SocketError::Protocol(
            ProtocolError::ResetWithoutClosingHandshake | ProtocolError::SendAfterClosing,
        ) => LinkError::ServerLeft,

        SocketError::Capacity(_) => LinkError::TooLarge,
        error => LinkError::Broken(Box::new(error)),
    }
}

#[cfg(test)]
mod tests;
