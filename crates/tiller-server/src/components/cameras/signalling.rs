use std::num::NonZeroU16;

use axum::{
    body::{Body, to_bytes},
    extract::Request,
    http::{
        HeaderValue, Method, StatusCode, Uri,
        header::{ACCEPT, CONNECTION, CONTENT_TYPE, HOST, LOCATION, USER_AGENT},
    },
    response::{IntoResponse as _, Response},
};
use tiller_protocol::calls::webcams::{
    FromAStreamer, FromAViewer, Signalling, SignallingError, WebRtcSession,
};
use tokio::time::timeout;

use super::{
    passing_on::{StreamerError, guarded_head, opened_at},
    watching::METHOD,
};
use crate::{
    ApiError, App,
    caller::Caller,
    cameras::streamers::AtStreamer,
    way_out::{OUR_NAME, Opened},
    webcams,
};

struct Heard {
    said: FromAStreamer,
    session: Option<WebRtcSession>,
}

pub(super) async fn say(caller: Caller, uri: Uri, request: Request) -> Result<Response, ApiError> {
    let app = caller.admitted(METHOD)?;
    let asked = streamer_at(&app, uri.path(), uri.query())?;

    let signalling = signalling_at(&app, &caller, &asked).await?;

    let _place = place(&app)?;
    let talking = async {
        let body = readable(request.into_body(), |source| {
            StreamerError::QuestionUnreadable {
                largest: Signalling::LARGEST_MESSAGE,
                source,
            }
        })
        .await?;
        let said = FromAViewer::read(signalling, &body).map_err(StreamerError::NotSignalling)?;

        answer_to(&asked, signalling, &said).await
    };
    let answer = within(&app, asked.port, talking).await?;

    let mut head = guarded_head(HeaderValue::from_static(signalling.kind()));
    let mut status = StatusCode::OK;

    if let Some(session) = answer.session {
        let location = signalling.address_of(uri.path(), &session);

        head.insert(LOCATION, location.parse().map_err(|_| not_named())?);
        status = StatusCode::CREATED;
    }

    Ok((status, head, answer.said.written(signalling)).into_response())
}

pub(super) async fn end(caller: Caller, uri: Uri) -> Result<Response, ApiError> {
    let app = caller.admitted(METHOD)?;
    let (door, name) = uri.path().rsplit_once('/').ok_or(ApiError::PathNotFound)?;

    let session = WebRtcSession::named(name).map_err(|_| ApiError::VerbNotAllowed)?;
    let asked = streamer_at(&app, door, uri.query())?;
    let signalling = signalling_at(&app, &caller, &asked).await?;

    if !signalling.is_ended_by_the_viewer() {
        return Err(ApiError::VerbNotAllowed);
    }

    let _place = place(&app)?;
    let of_the_session = AtStreamer {
        port: asked.port,
        path_and_query: signalling.address_of(&asked.path_and_query, &session),
    };

    within(&app, asked.port, async {
        let opened = opened_at(
            &of_the_session,
            request(&of_the_session, Method::DELETE, None)?,
        )
        .await?;

        accepted(&opened, asked.port)
    })
    .await?;

    Ok(StatusCode::NO_CONTENT.into_response())
}

fn streamer_at(app: &App, path: &str, query: Option<&str>) -> Result<AtStreamer, ApiError> {
    AtStreamer::of(&app.config().cameras.paths, path, query).ok_or(ApiError::PathNotFound)
}

async fn signalling_at(
    app: &App,
    caller: &Caller,
    asked: &AtStreamer,
) -> Result<Signalling, ApiError> {
    let visitor = caller.visitor();
    let asked = asked.as_signed();

    webcams::all(app)
        .await?
        .iter()
        .filter(|webcam| webcam.enabled)
        .find_map(|webcam| {
            let signalling = Signalling::of(&webcam.service)?;
            let address = signalling.address(&webcam.stream_url);
            let here = webcams::passed_on_here(app, &visitor, &address)?;

            (here.streamer.as_signed() == asked).then_some(signalling)
        })
        .ok_or(ApiError::VerbNotAllowed)
}

fn place(app: &App) -> Result<impl Drop + use<>, StreamerError> {
    app.cameras()
        .place_at_a_streamer()
        .ok_or_else(|| StreamerError::TooManyWatched {
            most: app.limits().streams_passed_on,
        })
}

async fn within<T>(
    app: &App,
    port: NonZeroU16,
    talking: impl Future<Output = Result<T, StreamerError>>,
) -> Result<T, StreamerError> {
    let longest = app.limits().camera_picture;

    timeout(longest, talking)
        .await
        .map_err(|_| StreamerError::TookTooLong {
            port,
            seconds: longest.as_secs(),
        })?
}

async fn answer_to(
    asked: &AtStreamer,
    signalling: Signalling,
    said: &FromAViewer,
) -> Result<Heard, StreamerError> {
    let port = asked.port;
    let not_understood = |source| StreamerError::SignalNotUnderstood { port, source };

    let body = (signalling.kind(), said.written(signalling));
    let opened = opened_at(asked, request(asked, Method::POST, Some(body))?).await?;

    accepted(&opened, port)?;

    let Opened { answer, connection } = opened;
    let location = answer.headers().get(LOCATION).cloned();
    let reading = readable(Body::new(answer.into_body()), |source| {
        StreamerError::AnswerUnreadable {
            port,
            largest: Signalling::LARGEST_MESSAGE,
            source,
        }
    });

    let body = tokio::select! {
        body = reading => body?,
        never = connection => match never {},
    };

    let session = if signalling.is_ended_by_the_viewer() {
        let named = location
            .as_ref()
            .and_then(|location| location.to_str().ok())
            .ok_or(SignallingError::UnfitSession)
            .and_then(WebRtcSession::located)
            .map_err(not_understood)?;

        Some(named)
    } else {
        None
    };

    Ok(Heard {
        said: FromAStreamer::read(signalling, said, &body).map_err(not_understood)?,
        session,
    })
}

fn request(
    asked: &AtStreamer,
    verb: Method,
    body: Option<(&str, String)>,
) -> Result<Request, StreamerError> {
    let request = Request::builder()
        .method(verb)
        .uri(&asked.path_and_query)
        .header(HOST, asked.authority())
        .header(USER_AGENT, OUR_NAME)
        .header(ACCEPT, "*/*")
        .header(CONNECTION, "close");

    let written = match body {
        Some((kind, body)) => request.header(CONTENT_TYPE, kind).body(Body::from(body)),
        None => request.body(Body::empty()),
    };

    written.map_err(|source| StreamerError::Unaskable {
        port: asked.port,
        source,
    })
}

fn accepted(opened: &Opened, port: NonZeroU16) -> Result<(), StreamerError> {
    let status = opened.answer.status();

    if status.is_success() {
        Ok(())
    } else {
        Err(StreamerError::Refused { port, status })
    }
}

async fn readable(
    body: Body,
    unreadable: impl Fn(axum::Error) -> StreamerError,
) -> Result<String, StreamerError> {
    let bytes = to_bytes(body, Signalling::LARGEST_MESSAGE)
        .await
        .map_err(&unreadable)?;

    String::from_utf8(bytes.into()).map_err(|source| unreadable(axum::Error::new(source)))
}

fn not_named() -> ApiError {
    StreamerError::NotSignalling(SignallingError::UnfitSession).into()
}
