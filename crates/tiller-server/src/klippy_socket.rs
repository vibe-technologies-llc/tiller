use axum::{
    body::Bytes,
    extract::{
        State, WebSocketUpgrade,
        ws::{CloseFrame, Message, Utf8Bytes, WebSocket, close_code},
    },
    response::Response,
};
use futures_util::{Sink, SinkExt as _, Stream, StreamExt as _};
use tokio::time::{Instant, MissedTickBehavior, interval_at, timeout};

use crate::{
    ApiError, App, Limits,
    access::{Purpose, Visitor},
    runs_the_printer::{Bridge, SocketReader, SocketWriter},
};

#[derive(Debug)]
enum Ending {
    ClientLeft,
    KlipperLeft,
    ShuttingDown,
    NoLongerAdmitted,
}

pub async fn upgrade(
    State(app): State<App>,
    visitor: Visitor,
    upgrade: WebSocketUpgrade,
) -> Result<Response, ApiError> {
    app.access().admit(&visitor, Purpose::Bridge)?;

    let klipper = app.klipper().ok_or(ApiError::PathNotFound)?;
    let slot = app.connections().reserve(true)?;
    let bridge = klipper.bridge().await?;
    let longest = app.limits().request_bytes;

    Ok(upgrade
        .max_message_size(longest)
        .max_frame_size(longest)
        .on_upgrade(async move |socket| {
            serve(&app, &visitor, bridge, socket).await;
            drop(slot);
        }))
}

async fn serve(app: &App, visitor: &Visitor, bridge: Bridge, socket: WebSocket) {
    let limits = app.limits();
    let (mut sink, mut stream) = socket.split();

    tracing::info!("a bridge to klipper opened");

    let ending = tokio::select! {
        ending = to_klipper(limits, &mut stream, bridge.writer) => ending,
        ending = to_client(limits, bridge.reader, &mut sink) => ending,
        () = app.connections().closing() => Ending::ShuttingDown,

        () = app.access().no_longer_admits(visitor, Purpose::Bridge) => {
            Ending::NoLongerAdmitted
        }
    };

    tracing::info!(?ending, "a bridge to klipper closed");

    let reason = match ending {
        Ending::ClientLeft => return,
        Ending::KlipperLeft => "Klippy Disconnected",
        Ending::ShuttingDown => "Server Shutdown",
        Ending::NoLongerAdmitted => "Unauthorized",
    };
    let farewell = Message::Close(Some(CloseFrame {
        code: close_code::AWAY,
        reason: reason.into(),
    }));

    let _ = timeout(limits.farewell, async {
        if sink.send(farewell).await.is_ok() {
            while let Some(Ok(_)) = stream.next().await {}
        }
    })
    .await;
}

async fn to_klipper<S>(limits: &Limits, stream: &mut S, mut writer: SocketWriter) -> Ending
where
    S: Stream<Item = Result<Message, axum::Error>> + Unpin,
{
    loop {
        let message = match timeout(limits.silence, stream.next()).await {
            Ok(Some(Ok(Message::Text(text)))) => Bytes::from(text),
            Ok(Some(Ok(Message::Binary(bytes)))) => bytes,
            Ok(Some(Ok(Message::Ping(_) | Message::Pong(_) | Message::Close(_)))) => continue,
            Ok(Some(Err(_)) | None) | Err(_) => return Ending::ClientLeft,
        };

        if writer.send(&message).await.is_err() {
            return Ending::KlipperLeft;
        }
    }
}

async fn to_client<S>(limits: &Limits, mut reader: SocketReader, sink: &mut S) -> Ending
where
    S: Sink<Message> + Unpin,
{
    let mut pings = interval_at(Instant::now() + limits.ping_every, limits.ping_every);

    pings.set_missed_tick_behavior(MissedTickBehavior::Delay);

    loop {
        let message = tokio::select! {
            message = reader.next() => match message {
                Ok(message) => framed(message),
                Err(_) => return Ending::KlipperLeft,
            },

            _ = pings.tick() => Message::Ping(Bytes::new()),
        };

        match timeout(limits.silence, sink.send(message)).await {
            Ok(Ok(())) => {}
            Ok(Err(_)) | Err(_) => return Ending::ClientLeft,
        }
    }
}

fn framed(message: Vec<u8>) -> Message {
    let message = Bytes::from(message);

    match Utf8Bytes::try_from(message.clone()) {
        Ok(text) => Message::Text(text),
        Err(_) => Message::Binary(message),
    }
}
