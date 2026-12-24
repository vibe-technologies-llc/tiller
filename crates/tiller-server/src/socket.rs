use std::sync::Arc;

use axum::{
    body::Bytes,
    extract::{
        State, WebSocketUpgrade,
        ws::{CloseFrame, Message, WebSocket, close_code},
    },
    response::Response,
};
use futures_util::{
    FutureExt as _, Sink, SinkExt as _, Stream, StreamExt as _,
    stream::{SplitSink, SplitStream},
};
use tokio::{
    sync::mpsc::Receiver,
    task::yield_now,
    time::{Instant, MissedTickBehavior, interval_at, timeout},
};

use crate::{
    ApiError, App, Connection, Context, Limits,
    access::{Purpose, Visitor},
    agents::Leaving,
    answered::{Answering, answering},
    cameras::CameraTrials,
    connection::{Frame, Open},
    detached::start_in_turn,
    rpc,
};

#[derive(Debug)]
enum Ending {
    Left,
    Silent,
    NotReading,
    HungUp,
    VoucherRanOut,
    ShuttingDown,
}

pub async fn upgrade(
    State(app): State<App>,
    visitor: Visitor,
    upgrade: WebSocketUpgrade,
) -> Result<Response, ApiError> {
    let visitor = visitor.on_a_connection();

    app.access().admit(&visitor, Purpose::Connect)?;

    let is_admitted = app.access().admit(&visitor, Purpose::Listen).is_ok();
    let place = app.connections().reserve(is_admitted)?;
    let longest = app.limits().request_bytes;

    Ok(upgrade
        .max_message_size(longest)
        .max_frame_size(longest)
        .on_upgrade(async move |socket| {
            let mut trials = CameraTrials::of(&app);
            let (open, frames) = app.connections().open(visitor, place);

            trials.begin_with(open.connection.id());

            let _leaving = Leaving::of(&app, &open.connection);

            serve(&app, &open, frames, socket).await;
        }))
}

async fn serve(app: &App, open: &Open, mut frames: Receiver<Frame>, socket: WebSocket) {
    let connection = &open.connection;
    let limits = app.limits();
    let id = connection.id();
    let visitor = connection.visitor();
    let address = visitor.address();

    tracing::info!(id, %address, "a client connected");

    let (mut sink, mut stream) = socket.split();

    let ending = tokio::select! {
        ending = read(app, connection, &mut stream) => ending,
        ending = write(limits, &mut frames, &mut sink) => ending,
        () = connection.dropped() => Ending::NotReading,
        () = visitor.voucher_runs_out() => Ending::VoucherRanOut,
        () = app.connections().closing() => Ending::ShuttingDown,
    };

    tracing::info!(id, ?ending, "a client is gone");

    match ending {
        Ending::HungUp | Ending::VoucherRanOut => {
            take_what_has_arrived(app, connection, &mut stream).await;
        }

        Ending::ShuttingDown => {
            let _ = timeout(limits.farewell, say_goodbye(&mut sink, &mut stream)).await;
        }

        Ending::Left | Ending::Silent | Ending::NotReading => {}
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

        take(app, connection, message).await;
        yield_now().await;
    }
}

async fn take_what_has_arrived<S>(app: &App, connection: &Arc<Connection>, stream: &mut S)
where
    S: Stream<Item = Result<Message, axum::Error>> + Unpin,
{
    for _ in 0..app.limits().running_per_connection {
        let Some(Some(Ok(message))) = stream.next().now_or_never() else {
            return;
        };

        take(app, connection, message).await;
    }
}

async fn take(app: &App, connection: &Arc<Connection>, message: Message) {
    let message = match message {
        Message::Text(text) => Bytes::from(text),
        Message::Binary(bytes) => bytes,
        Message::Ping(_) | Message::Pong(_) | Message::Close(_) => return,
    };

    let (answering, answered) = answering();

    let context = Context {
        app: app.clone(),
        visitor: connection.visitor(),
        connection: Some(connection.clone()),
        answered,
        places: None,
    };

    start_in_turn(answer(context, connection.clone(), message, answering)).await;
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
                Some(Frame::Text { text, unread }) => (Message::Text(text), unread),
                Some(Frame::HangUp) => return Ending::HungUp,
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

#[cfg(test)]
mod tests {
    use axum::http::HeaderMap;
    use futures_util::stream;
    use serde_json::{Map, Value, json};
    use tiller_config::Config;

    use super::*;
    use crate::{Registry, access::Moment};

    #[tokio::test]
    async fn a_client_hung_up_on_is_heard_to_its_last_word() {
        let folder = tempfile::tempdir().unwrap();
        let (told, mut heard) = tokio::sync::mpsc::unbounded_channel();
        let mut registry = Registry::default();
        let mut config = Config::default();

        config.files.data = Some(folder.path().join("data"));
        config.files.klipper = Some(folder.path().join("klipper"));
        config.klippy.socket = Some(folder.path().join("klippy.sock"));
        registry
            .add(
                "test.say",
                None,
                move |_: Context, word: Map<String, Value>| {
                    let told = told.clone();

                    async move {
                        told.send(word["word"].clone()).unwrap();

                        Ok::<_, ApiError>("ok")
                    }
                },
            )
            .unwrap();

        let app = App::assemble(config, registry, Limits::default()).unwrap();
        let at_home: Visitor = app.access().visitor(
            ([127, 0, 0, 1], 1).into(),
            &HeaderMap::new(),
            "",
            None,
            Moment::now(),
        );
        let place = app.connections().reserve(true).unwrap();

        let (open, _frames) = app.connections().open(at_home, place);
        let words = [1, 2].map(|word| {
            let call = json!({"jsonrpc": "2.0", "method": "test.say", "params": {"word": word}});

            Ok(Message::text(call.to_string()))
        });

        let mut arrived = stream::iter(words).chain(stream::pending());

        take_what_has_arrived(&app, &open.connection, &mut arrived).await;

        assert_eq!(heard.recv().await, Some(json!(1)));
        assert_eq!(heard.recv().await, Some(json!(2)));
    }
}
