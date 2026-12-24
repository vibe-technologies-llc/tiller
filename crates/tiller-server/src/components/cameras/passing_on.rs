use std::{convert::Infallible, io, num::NonZeroU16};

use axum::{
    Router,
    body::{Body, Bytes, HttpBody as _, to_bytes},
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
use tiller_protocol::calls::webcams::SignallingError;
use tokio::{
    net::TcpStream,
    sync::{
        OwnedSemaphorePermit,
        mpsc::{Sender, channel},
    },
    task::spawn_blocking,
    time::timeout,
};

use super::{
    signalling::{end, say},
    watching::{METHOD, NOT_KEPT, NOT_NAMED_TO_OTHERS, Watcher, until_watching_ends},
};
use crate::{
    AccessError, ApiError, App, Refusal,
    caller::Caller,
    cameras::{
        playlist::{self, Resource},
        streamers::AtStreamer,
    },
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
    #[error(
        "the playlist from the streamer on port {port} could not be read within {largest} bytes"
    )]
    PlaylistUnreadable {
        port: NonZeroU16,
        largest: usize,
        #[source]
        source: axum::Error,
    },
    #[error("the streamer on port {port} gave an invalid or unsupported playlist")]
    InvalidPlaylist { port: NonZeroU16 },
    #[error("a streamer is not told that, since {0}")]
    NotSignalling(#[source] SignallingError),
    #[error("what a streamer is told has to be text of {largest} bytes at most")]
    QuestionUnreadable {
        largest: usize,
        #[source]
        source: axum::Error,
    },
    #[error("the answer of the streamer on port {port} was not understood, since {source}")]
    SignalNotUnderstood {
        port: NonZeroU16,
        source: SignallingError,
    },
    #[error("the answer of the streamer on port {port} could not be read within {largest} bytes")]
    AnswerUnreadable {
        port: NonZeroU16,
        largest: usize,
        #[source]
        source: axum::Error,
    },
}

impl StreamerError {
    pub fn status(&self) -> StatusCode {
        match self {
            Self::Unreachable { .. }
            | Self::Unaskable { .. }
            | Self::BrokenOff { .. }
            | Self::Refused { .. }
            | Self::PlaylistUnreadable { .. }
            | Self::InvalidPlaylist { .. }
            | Self::SignalNotUnderstood { .. }
            | Self::AnswerUnreadable { .. }
            | Self::NoPictures { .. } => StatusCode::BAD_GATEWAY,

            Self::TookTooLong { .. } => StatusCode::GATEWAY_TIMEOUT,
            Self::TooManyWatched { .. } => StatusCode::SERVICE_UNAVAILABLE,
            Self::NotSignalling(_) => StatusCode::BAD_REQUEST,
            Self::QuestionUnreadable { .. } => StatusCode::PAYLOAD_TOO_LARGE,
        }
    }
}

pub fn routes(section: &CamerasSection) -> Router<App> {
    let passed_on = || get(from_a_streamer).post(say).delete(end);

    section.paths.keys().fold(Router::new(), |router, path| {
        router
            .route(path.as_str(), passed_on())
            .route(&format!("{path}/"), passed_on())
            .route(&format!("{path}/{{*rest}}"), passed_on())
    })
}

async fn from_a_streamer(caller: Caller, uri: Uri) -> Result<Response, ApiError> {
    let (app, asked, pass) = caller.admitted_to_streamer(METHOD, &uri)?;

    let place =
        app.cameras()
            .place_at_a_streamer()
            .ok_or_else(|| StreamerError::TooManyWatched {
                most: app.limits().streams_passed_on,
            })?;
    let opened = answer_to(&app, &asked).await?;

    let watcher = Watcher {
        visitor: caller.visitor(),
        pass,
    };
    let resource = watcher.pass.as_ref().and_then(|pass| pass.resource);
    let mut head = head_for(&opened, asked.port, resource)?;

    if resource == Some(Resource::Playlist) {
        let body = playlist_body(&app, &watcher, opened, place, uri.path(), asked.port).await?;

        head.insert(CONTENT_LENGTH, body.len().into());
        return Ok((head, body).into_response());
    }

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

    timeout(within, opened_at(asked, request))
        .await
        .map_err(|_| StreamerError::TookTooLong {
            port,
            seconds: within.as_secs(),
        })?
}

pub(super) async fn opened_at(
    asked: &AtStreamer,
    request: Request<Body>,
) -> Result<Opened, StreamerError> {
    let port = asked.port;
    let stream = TcpStream::connect(asked.authority())
        .await
        .map_err(|source| StreamerError::Unreachable { port, source })?;

    open(stream, request)
        .await
        .map_err(|source| StreamerError::BrokenOff { port, source })
}

pub(super) fn guarded_head(kind: HeaderValue) -> HeaderMap {
    HeaderMap::from_iter([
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
    ])
}

fn head_for(
    opened: &Opened,
    port: NonZeroU16,
    resource: Option<Resource>,
) -> Result<HeaderMap, StreamerError> {
    let status = opened.answer.status();

    if status != StatusCode::OK {
        return Err(StreamerError::Refused { port, status });
    }

    let kind = opened
        .answer
        .headers()
        .get(CONTENT_TYPE)
        .filter(|kind| {
            kind.to_str().is_ok_and(|kind| match resource {
                Some(Resource::Playlist) => PLAYLISTS.contains(&media_type(kind).as_str()),
                Some(Resource::Key) => media_type(kind) == "application/octet-stream",

                Some(Resource::Media) => {
                    let kind = media_type(kind);

                    kind.starts_with("video/")
                        || kind.starts_with("audio/")
                        || kind == "application/octet-stream"
                }

                None => shows_a_camera(kind),
            })
        })
        .cloned()
        .ok_or(StreamerError::NoPictures { port })?;

    let mut head = guarded_head(kind);

    if let Some(length) = opened.answer.body().size_hint().exact() {
        head.insert(CONTENT_LENGTH, length.into());
    }

    Ok(head)
}

fn media_type(kind: &str) -> String {
    kind.split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
}

fn shows_a_camera(kind: &str) -> bool {
    let kind = media_type(kind);

    let is_a_picture = kind.starts_with("image/") && kind != PICTURE_WITH_SCRIPTS;

    is_a_picture
        || kind.starts_with("video/")
        || kind == PICTURE_AFTER_PICTURE
        || PLAYLISTS.contains(&kind.as_str())
}

async fn playlist_body(
    app: &App,
    watcher: &Watcher,
    Opened { answer, connection }: Opened,
    place: OwnedSemaphorePermit,
    path: &str,
    port: NonZeroU16,
) -> Result<String, ApiError> {
    let within = app.limits().camera_picture;
    let refused = || AccessError::Refused(Refusal::Unknown);
    let rewriting = async {
        let reading = to_bytes(Body::new(answer.into_body()), playlist::LARGEST);
        let bytes = tokio::select! {
            read = reading => read.map_err(|source| StreamerError::PlaylistUnreadable { port, largest: playlist::LARGEST, source })?,
            never = connection => match never {},
        };
        let pass = watcher.pass.as_ref().ok_or_else(refused)?;
        let sign = app.access().playlist_signer(pass).ok_or_else(refused)?;
        let path = path.to_owned();
        let shared = app.clone();

        spawn_blocking(move || {
            let _place = place;
            let text = str::from_utf8(&bytes).ok()?;

            playlist::rewritten(text, &path, &shared.config().cameras.paths, sign)
        })
        .await
        .map_err(|_| ApiError::HandlerPanicked)?
        .ok_or_else(|| StreamerError::InvalidPlaylist { port }.into())
    };

    tokio::select! {
        () = until_watching_ends(app, watcher) => Err(refused().into()),
        result = timeout(within, rewriting) => result.map_err(|_| StreamerError::TookTooLong { port, seconds: within.as_secs() })?,
    }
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
