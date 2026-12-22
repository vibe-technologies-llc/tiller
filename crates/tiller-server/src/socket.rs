use std::{net::SocketAddr, sync::Arc};

use axum::{
    body::Bytes,
    extract::{
        ConnectInfo, RawQuery, State, WebSocketUpgrade,
        ws::{CloseFrame, Message, WebSocket, close_code},
    },
    http::HeaderMap,
    response::Response,
};
use futures_util::{
    Sink, SinkExt as _, Stream, StreamExt as _,
    stream::{SplitSink, SplitStream},
};
use tokio::{
    sync::mpsc::Receiver,
    task::yield_now,
    time::{Instant, MissedTickBehavior, interval_at, timeout},
};

use crate::{
    ApiError, App, Connection, Context, Limits,
    access::{Moment, Purpose},
    answered::{Answering, answering},
    connection::{Frame, Open},
    detached::start_in_turn,
    rpc,
};

#[derive(Debug)]
enum Ending {
    Left,
    Silent,
    NotReading,
    ShuttingDown,
}

pub async fn upgrade(
    State(app): State<App>,
    ConnectInfo(address): ConnectInfo<SocketAddr>,
    RawQuery(query): RawQuery,
    headers: HeaderMap,
    upgrade: WebSocketUpgrade,
) -> Result<Response, ApiError> {
    let query = query.unwrap_or_default();
    let visitor = app
        .access()
        .visitor(address, &headers, &query, Moment::now());

    app.access().admit(&visitor, Purpose::Connect)?;

    let is_admitted = app.access().admit(&visitor, Purpose::Listen).is_ok();
    let place = app.connections().reserve(is_admitted)?;
    let longest = app.limits().request_bytes;

    Ok(upgrade
        .max_message_size(longest)
        .max_frame_size(longest)
        .on_upgrade(async move |socket| {
            let (open, frames) = app.connections().open(visitor, place);

            serve(&app, &open, frames, socket).await;
        }))
}

async fn serve(app: &App, open: &Open, mut frames: Receiver<Frame>, socket: WebSocket) {
    let connection = &open.connection;
    let limits = app.limits();
    let id = connection.id();
    let address = connection.visitor().address();

    tracing::info!(id, %address, "a client connected");

    let (mut sink, mut stream) = socket.split();

    let ending = tokio::select! {
        ending = read(app, connection, &mut stream) => ending,
        ending = write(limits, &mut frames, &mut sink) => ending,
        () = connection.dropped() => Ending::NotReading,
        () = app.connections().closing() => Ending::ShuttingDown,
    };

    tracing::info!(id, ?ending, "a client is gone");

    if matches!(ending, Ending::ShuttingDown) {
        let _ = timeout(limits.farewell, say_goodbye(&mut sink, &mut stream)).await;
    }
}

async fn read<S>(app: &App, connection: &Arc<Connection>, stream: &mut S) -> Ending
where
    S: Stream<Item = Result<Message, axum::Error>> + Unpin,
{
    loop {
        let message = match timeout(app.limits().silence, stream.next()).await {
            Ok(Some(Ok(message))) => message,
            Ok(Some(Err(_)) | None) => return Ending::Left,
            Err(_) => return Ending::Silent,
        };

        let message = match message {
            Message::Text(text) => Bytes::from(text),
            Message::Binary(bytes) => bytes,
            Message::Ping(_) | Message::Pong(_) | Message::Close(_) => continue,
        };

        let (answering, answered) = answering();

        let context = Context {
            app: app.clone(),
            visitor: connection.visitor(),
            connection: Some(connection.clone()),
            answered,
        };

        start_in_turn(answer(context, connection.clone(), message, answering)).await;
        yield_now().await;
    }
}

async fn answer(
    context: Context,
    connection: Arc<Connection>,
    message: Bytes,
    _answering: Answering,
) {
    if let Some(reply) = rpc::answer(&context, &message).await {
        connection.reply(reply).await;
    }
}

async fn write<S>(limits: &Limits, frames: &mut Receiver<Frame>, sink: &mut S) -> Ending
where
    S: Sink<Message> + Unpin,
{
    let mut pings = interval_at(Instant::now() + limits.ping_every, limits.ping_every);

    pings.set_missed_tick_behavior(MissedTickBehavior::Delay);

    loop {
        let (message, _unread) = tokio::select! {
            frame = frames.recv() => match frame {
                Some(frame) => (Message::Text(frame.text), frame.unread),
                None => return Ending::Left,
            },

            _ = pings.tick() => (Message::Ping(Bytes::new()), None),
        };

        match timeout(limits.silence, sink.send(message)).await {
            Ok(Ok(())) => {}
            Ok(Err(_)) => return Ending::Left,
            Err(_) => return Ending::NotReading,
        }
    }
}

async fn say_goodbye(
    sink: &mut SplitSink<WebSocket, Message>,
    stream: &mut SplitStream<WebSocket>,
) {
    let farewell = Message::Close(Some(CloseFrame {
        code: close_code::AWAY,
        reason: "Server Shutdown".into(),
    }));

    if sink.send(farewell).await.is_ok() {
        while let Some(Ok(_)) = stream.next().await {}
    }
}
