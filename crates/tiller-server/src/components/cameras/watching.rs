use std::{convert::Infallible, sync::Arc};

use axum::{
    Router,
    body::{Body, Bytes},
    extract::{
        Path, Query, RawQuery, WebSocketUpgrade,
        ws::{CloseFrame, Message, WebSocket, close_code},
    },
    http::header::{CACHE_CONTROL, CONTENT_TYPE, PRAGMA, REFERRER_POLICY},
    response::{IntoResponse as _, Response},
    routing::get,
};
use futures_util::{SinkExt as _, StreamExt as _, stream};
use serde::Deserialize;
use tiller_camera::{Picture, PictureViewer, VideoPiece, VideoViewer};
use tiller_config::CamerasSection;
use tiller_protocol::calls::cameras::{PICTURES_PATH, VIDEO_PATH, VideoNews};
use tokio::{
    sync::mpsc::{Sender, channel},
    time::{Instant, MissedTickBehavior, interval_at, timeout},
};

use crate::{
    ApiError, App,
    access::{CameraPass, Purpose, Visitor},
    caller::Caller,
    cameras::{address::token_in, streamers::AtStreamer},
};

pub(super) const METHOD: &str = "tiller.cameras.watch";
const USUAL_PATHS: [&str; 2] = ["/webcam", "/webcam/"];
pub(super) const NOT_KEPT: &str = "no-cache, no-store, must-revalidate, private, max-age=0";
pub(super) const NOT_NAMED_TO_OTHERS: &str = "no-referrer";
const PICTURE: &str = "image/jpeg";
const PICTURES: &str = "multipart/x-mixed-replace;boundary=tiller";
const FIRST_BOUNDARY: &[u8] = b"--tiller\r\n";
const NEXT_BOUNDARY: &[u8] = b"\r\n--tiller\r\n";
const LONGEST_QUESTION: usize = 1024;

#[derive(Deserialize)]
struct Wanted {
    action: Option<String>,
}

pub(super) struct Watcher {
    pub visitor: Arc<Visitor>,
    pub pass: Option<CameraPass>,
}

impl Watcher {
    async fn may_watch_no_longer(&self, app: &App) {
        let access = app.access();

        match &self.pass {
            Some(pass) => access.no_longer_honours(pass, &self.visitor).await,

            None => {
                access
                    .no_longer_admits(&self.visitor, Purpose::Call(METHOD))
                    .await;
            }
        }
    }
}

pub fn routes(section: &CamerasSection) -> Router<App> {
    let usual = USUAL_PATHS
        .into_iter()
        .filter(|path| AtStreamer::of(&section.paths, path, None).is_none())
        .fold(Router::new(), |router, path| {
            router.route(path, get(first_camera))
        });

    usual
        .route(PICTURES_PATH, get(one_camera))
        .route(VIDEO_PATH, get(video))
}

async fn first_camera(caller: Caller, Query(wanted): Query<Wanted>) -> Result<Response, ApiError> {
    let app = caller.admitted(METHOD)?;
    let uid = app
        .cameras()
        .first_that_is_on()
        .ok_or(ApiError::NoCameraIsOn)?;
    let watcher = Watcher {
        visitor: caller.visitor(),
        pass: None,
    };

    pictures(app, watcher, &uid, wanted.action.as_deref()).await
}

async fn one_camera(
    caller: Caller,
    Path(uid): Path<String>,
    RawQuery(query): RawQuery,
    Query(wanted): Query<Wanted>,
) -> Result<Response, ApiError> {
    let token = token_in(query.as_deref().unwrap_or_default());
    let (app, pass) = caller.admitted_to_camera(METHOD, &uid, token.as_ref())?;
    let watcher = Watcher {
        visitor: caller.visitor(),
        pass,
    };

    pictures(app, watcher, &uid, wanted.action.as_deref()).await
}

async fn pictures(
    app: App,
    watcher: Watcher,
    uid: &str,
    action: Option<&str>,
) -> Result<Response, ApiError> {
    match action {
        None | Some("stream") => stream_of(app, watcher, uid),
        Some("snapshot") => snapshot_of(&app, uid).await,
        Some(other) => Err(ApiError::UnknownCameraAction(other.to_owned())),
    }
}

async fn snapshot_of(app: &App, uid: &str) -> Result<Response, ApiError> {
    let picture = app.cameras().engine().snapshot(uid).await?;

    let head = [
        (CONTENT_TYPE, PICTURE),
        (CACHE_CONTROL, NOT_KEPT),
        (PRAGMA, "no-cache"),
        (REFERRER_POLICY, NOT_NAMED_TO_OTHERS),
    ];

    Ok((head, picture.jpeg).into_response())
}

fn stream_of(app: App, watcher: Watcher, uid: &str) -> Result<Response, ApiError> {
    let viewer = app.cameras().engine().pictures(uid)?;
    let (pieces, mut waiting) = channel(1);

    tokio::spawn(pass_pictures_on(app, watcher, viewer, pieces));

    let body = Body::from_stream(stream::poll_fn(move |context| {
        waiting
            .poll_recv(context)
            .map(|piece| piece.map(Ok::<Bytes, Infallible>))
    }));
    let head = [
        (CONTENT_TYPE, PICTURES),
        (CACHE_CONTROL, NOT_KEPT),
        (PRAGMA, "no-cache"),
        (REFERRER_POLICY, NOT_NAMED_TO_OTHERS),
    ];

    Ok((head, body).into_response())
}

fn part(picture: &Picture) -> Bytes {
    let head = format!(
        "Content-Type: {PICTURE}\r\nContent-Length: {}\r\n\r\n",
        picture.jpeg.len()
    );

    [head.as_bytes(), &picture.jpeg, NEXT_BOUNDARY]
        .concat()
        .into()
}

pub(super) async fn until_watching_ends(app: &App, watcher: &Watcher) {
    tokio::select! {
        () = app.connections().closing() => {}
        () = watcher.may_watch_no_longer(app) => {}
    }
}

async fn pass_pictures_on(
    app: App,
    watcher: Watcher,
    mut viewer: PictureViewer,
    pieces: Sender<Bytes>,
) {
    let silence = app.limits().silence;

    let passing_on = async {
        if pieces.send(FIRST_BOUNDARY.into()).await.is_err() {
            return;
        }

        while let Some(picture) = viewer.next().await {
            if !matches!(
                timeout(silence, pieces.send(part(&picture))).await,
                Ok(Ok(()))
            ) {
                return;
            }
        }
    };

    tokio::select! {
        () = passing_on => {}
        () = pieces.closed() => {}
        () = until_watching_ends(&app, &watcher) => {}
    }
}

async fn video(
    caller: Caller,
    Path(uid): Path<String>,
    upgrade: WebSocketUpgrade,
) -> Result<Response, ApiError> {
    let app = caller.admitted(METHOD)?;
    let watcher = Watcher {
        visitor: caller.visitor(),
        pass: None,
    };
    let viewer = app.cameras().engine().video(&uid)?;

    Ok(upgrade
        .max_message_size(LONGEST_QUESTION)
        .on_upgrade(async move |socket| pass_video_on(app, watcher, viewer, socket).await))
}

async fn pass_video_on(app: App, watcher: Watcher, mut viewer: VideoViewer, socket: WebSocket) {
    let limits = app.limits();
    let (mut sink, mut stream) = socket.split();

    let listening =
        async { while let Ok(Some(Ok(_))) = timeout(limits.silence, stream.next()).await {} };

    let passing_on = async {
        let mut pings = interval_at(Instant::now() + limits.ping_every, limits.ping_every);

        pings.set_missed_tick_behavior(MissedTickBehavior::Delay);

        loop {
            let messages = tokio::select! {
                piece = viewer.next() => match piece {
                    Some(piece) => messages_for(piece),
                    None => return,
                },

                _ = pings.tick() => vec![Message::Ping(Bytes::new())],
            };

            for message in messages {
                if !matches!(
                    timeout(limits.silence, sink.send(message)).await,
                    Ok(Ok(()))
                ) {
                    return;
                }
            }
        }
    };

    tokio::select! {
        () = listening => return,
        () = passing_on => {}
        () = until_watching_ends(&app, &watcher) => {}
    }

    let farewell = Message::Close(Some(CloseFrame {
        code: close_code::AWAY,
        reason: "the camera is off".into(),
    }));

    let _ = timeout(limits.farewell, sink.send(farewell)).await;
}

fn messages_for(piece: VideoPiece) -> Vec<Message> {
    match piece {
        VideoPiece::Begins { codec, head } => {
            let news = serde_json::to_string(&VideoNews::Begins { codec });

            news.map_or_else(
                |_| Vec::new(),
                |news| vec![Message::text(news), Message::Binary(head)],
            )
        }

        VideoPiece::Fragment { data, .. } => vec![Message::Binary(data)],
    }
}
