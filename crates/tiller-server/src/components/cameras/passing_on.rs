use std::{convert::Infallible, io, num::NonZeroU16};

use axum::{
    Router,
    body::{Body, Bytes, HttpBody as _},
    extract::Request,
    http::{
        HeaderMap, HeaderValue, StatusCode, Uri,
        header::{
            ACCEPT, CACHE_CONTROL, CONNECTION, CONTENT_LENGTH, CONTENT_SECURITY_POLICY,
            CONTENT_TYPE, HOST, PRAGMA, REFERRER_POLICY, USER_AGENT, X_CONTENT_TYPE_OPTIONS,
        },
    },
    response::{IntoResponse as _, Response},
    routing::get,
};
use futures_util::{StreamExt as _, stream};
use thiserror::Error;
use tiller_config::CamerasSection;
use tokio::{
    net::TcpStream,
    sync::{
        OwnedSemaphorePermit,
        mpsc::{Sender, channel},
    },
    time::timeout,
};

use super::watching::{METHOD, NOT_KEPT, NOT_NAMED_TO_OTHERS, Watcher, until_watching_ends};
use crate::{
    ApiError, App,
    caller::Caller,
    cameras::streamers::AtStreamer,
    way_out::{OUR_NAME, Opened, open},
};

const NO_PAGE_OF_OURS: &str = "sandbox";
const NOTHING_BUT_ITS_TYPE: &str = "nosniff";
const PICTURE_AFTER_PICTURE: &str = "multipart/x-mixed-replace";
const PICTURE_WITH_SCRIPTS: &str = "image/svg+xml";
const PLAYLISTS: [&str; 2] = ["application/vnd.apple.mpegurl", "application/x-mpegurl"];

#[derive(Debug, Error)]
pub enum StreamerError {
    #[error("the streamer on port {port} cannot be reached")]
    Unreachable {
        port: NonZeroU16,
        #[source]
        source: io::Error,
    },
    #[error("the streamer on port {port} cannot be asked for that")]
    Unaskable {
        port: NonZeroU16,
        #[source]
        source: axum::http::Error,
    },
    #[error("the streamer on port {port} did not answer within {seconds} s")]
    TookTooLong { port: NonZeroU16, seconds: u64 },
    #[error("the streamer on port {port} gave no proper answer")]
    BrokenOff {
        port: NonZeroU16,
        #[source]
        source: hyper::Error,
    },
    #[error("the streamer on port {port} answered {status}")]
    Refused {
        port: NonZeroU16,
        status: StatusCode,
    },
    #[error("the streamer on port {port} gave neither pictures nor video")]
    NoPictures { port: NonZeroU16 },
    #[error("at most {most} streams of streamers are passed on at once")]
    TooManyWatched { most: usize },
}

impl StreamerError {
    pub fn status(&self) -> StatusCode {
        match self {
            Self::Unreachable { .. }
            | Self::Unaskable { .. }
            | Self::BrokenOff { .. }
            | Self::Refused { .. }
            | Self::NoPictures { .. } => StatusCode::BAD_GATEWAY,

            Self::TookTooLong { .. } => StatusCode::GATEWAY_TIMEOUT,
            Self::TooManyWatched { .. } => StatusCode::SERVICE_UNAVAILABLE,
        }
    }
}

pub fn routes(section: &CamerasSection) -> Router<App> {
    section.paths.keys().fold(Router::new(), |router, path| {
        router
            .route(path.as_str(), get(from_a_streamer))
            .route(&format!("{path}/"), get(from_a_streamer))
            .route(&format!("{path}/{{*rest}}"), get(from_a_streamer))
    })
}

async fn from_a_streamer(caller: Caller, uri: Uri) -> Result<Response, ApiError> {
    let app = caller.admitted(METHOD)?;
    let asked = AtStreamer::of(&app.config().cameras.paths, uri.path(), uri.query())
        .ok_or(ApiError::PathNotFound)?;

    let place =
        app.cameras()
            .place_at_a_streamer()
            .ok_or_else(|| StreamerError::TooManyWatched {
                most: app.limits().streams_passed_on,
            })?;
    let opened = answer_to(&app, &asked).await?;

    let watcher = Watcher {
        visitor: caller.visitor(),
        pass: None,
    };
    let head = head_for(&opened, asked.port)?;
    let (pieces, mut waiting) = channel(1);

    tokio::spawn(pass_on(app, watcher, opened, place, pieces));

    let body = Body::from_stream(stream::poll_fn(move |context| {
        waiting
            .poll_recv(context)
            .map(|piece| piece.map(Ok::<Bytes, Infallible>))
    }));

    Ok((head, body).into_response())
}

async fn answer_to(app: &App, asked: &AtStreamer) -> Result<Opened, StreamerError> {
    let port = asked.port;
    let within = app.limits().camera_picture;

    let request = Request::get(&asked.path_and_query)
        .header(HOST, asked.authority())
        .header(USER_AGENT, OUR_NAME)
        .header(ACCEPT, "*/*")
        .header(CONNECTION, "close")
        .body(Body::empty())
        .map_err(|source| StreamerError::Unaskable { port, source })?;

    let answering = async {
        let stream = TcpStream::connect(asked.authority())
            .await
            .map_err(|source| StreamerError::Unreachable { port, source })?;

        open(stream, request)
            .await
            .map_err(|source| StreamerError::BrokenOff { port, source })
    };

    timeout(within, answering)
        .await
        .map_err(|_| StreamerError::TookTooLong {
            port,
            seconds: within.as_secs(),
        })?
}

fn head_for(opened: &Opened, port: NonZeroU16) -> Result<HeaderMap, StreamerError> {
    let status = opened.answer.status();

    if status != StatusCode::OK {
        return Err(StreamerError::Refused { port, status });
    }

    let kind = opened
        .answer
        .headers()
        .get(CONTENT_TYPE)
        .filter(|kind| kind.to_str().is_ok_and(shows_a_camera))
        .cloned()
        .ok_or(StreamerError::NoPictures { port })?;

    let mut head = HeaderMap::from_iter([
        (CONTENT_TYPE, kind),
        (CACHE_CONTROL, HeaderValue::from_static(NOT_KEPT)),
        (PRAGMA, HeaderValue::from_static("no-cache")),
        (
            REFERRER_POLICY,
            HeaderValue::from_static(NOT_NAMED_TO_OTHERS),
        ),
        (
            CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(NO_PAGE_OF_OURS),
        ),
        (
            X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static(NOTHING_BUT_ITS_TYPE),
        ),
    ]);

    if let Some(length) = opened.answer.body().size_hint().exact() {
        head.insert(CONTENT_LENGTH, length.into());
    }

    Ok(head)
}

fn shows_a_camera(kind: &str) -> bool {
    let kind = kind
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();

    let is_a_picture = kind.starts_with("image/") && kind != PICTURE_WITH_SCRIPTS;

    is_a_picture
        || kind.starts_with("video/")
        || kind == PICTURE_AFTER_PICTURE
        || PLAYLISTS.contains(&kind.as_str())
}

async fn pass_on(
    app: App,
    watcher: Watcher,
    Opened { answer, connection }: Opened,
    _place: OwnedSemaphorePermit,
    pieces: Sender<Bytes>,
) {
    let silence = app.limits().silence;
    let mut arriving = Body::new(answer.into_body()).into_data_stream();

    let passing_on = async {
        while let Ok(Some(Ok(piece))) = timeout(silence, arriving.next()).await {
            if !matches!(timeout(silence, pieces.send(piece)).await, Ok(Ok(()))) {
                return;
            }
        }
    };

    tokio::select! {
        () = passing_on => {}
        () = pieces.closed() => {}
        () = until_watching_ends(&app, &watcher) => {}
        never = connection => match never {},
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_pictures_and_video_show_a_camera() {
        for kind in [
            "image/jpeg",
            "Image/JPEG",
            "multipart/x-mixed-replace;boundary=frame",
            "multipart/x-mixed-replace; boundary=\"frame\"",
            "video/mp4",
            "video/x-matroska",
            "application/vnd.apple.mpegurl",
        ] {
            assert!(shows_a_camera(kind), "{kind}");
        }

        for kind in [
            "",
            "text/html",
            "text/html; image/jpeg",
            "image/svg+xml",
            "Image/SVG+XML; charset=utf-8",
            "multipart/mixed",
            "text/javascript",
            "application/pdf",
            "application/json",
        ] {
            assert!(!shows_a_camera(kind), "{kind}");
        }
    }
}
