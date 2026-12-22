use std::{cell::RefCell, future::pending, time::Duration};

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

use crate::{Address, LinkError, Timing, shared::Shared, vigil::Vigil};

const LONGEST_NAP: Duration = Duration::from_secs(5);

pub async fn talk<S>(
    shared: &Shared,
    socket: WebSocketStream<S>,
    address: &Address,
    timing: &Timing,
) -> LinkError
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let vigil = RefCell::new(Vigil::new(timing.clone(), Instant::now()));
    let (sink, stream) = socket.split();

    select! {
        problem = listen(shared, stream, &vigil, address) => problem,
        problem = write(shared, sink, &vigil, timing.silence) => problem,
        problem = give_up_a_slow_farewell(shared, timing.farewell) => problem,
    }
}

async fn listen<S>(
    shared: &Shared,
    mut stream: SplitStream<WebSocketStream<S>>,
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

                _ => has_understood = true,
            }
        }

        yield_now().await;
    }
}

async fn write<S>(
    shared: &Shared,
    mut sink: SplitSink<WebSocketStream<S>, Message>,
    vigil: &RefCell<Vigil>,
    limit: Duration,
) -> LinkError
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let mut send = async |message| match timeout(limit, sink.send(message)).await {
        Ok(sent) => sent.map_err(lost),
        Err(_) => Err(LinkError::NotReading),
    };

    loop {
        let is_the_last_round = shared.is_closing();

        while let Some(frame) = shared.next_frame() {
            if let Err(problem) = send(Message::text(frame)).await {
                return problem;
            }
        }

        if is_the_last_round {
            return match send(Message::Close(None)).await {
                Ok(()) => pending().await,
                Err(problem) => problem,
            };
        }

        let now = Instant::now();
        let ping_at = vigil.borrow().ping_at();

        if ping_at <= now {
            vigil.borrow_mut().pinged(now);

            if let Err(problem) = send(Message::Ping(Vec::new().into())).await {
                return problem;
            }

            continue;
        }

        select! {
            () = shared.something_to_write() => {}
            () = sleep_until(ping_at) => {}
            () = shared.closing() => {}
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
