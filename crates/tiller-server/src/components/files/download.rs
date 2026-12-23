mod conditions;

use std::{io, sync::Arc};

use axum::{
    Json,
    body::Body,
    extract::{Path, rejection::PathRejection},
    http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header},
    response::{IntoResponse as _, Response},
};
use futures_util::stream;
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use serde_json::{Map, Value};
use tiller_files::{Address, Download, FilesError};
use tiller_protocol::{Call as _, calls::files::DeleteFile};
use tokio::task::spawn_blocking;

use self::conditions::{Portion, is_unchanged, portion_of};
use crate::{ApiError, App, caller::Caller, files::Pace};

const METHOD: &str = "server.files.download";
const OUR_LOG: &str = "moonraker.log";

const READ_AT_ONCE: u64 = 256 * 1024;

const NOTHING_RUNS_HERE: HeaderValue = HeaderValue::from_static("default-src 'none'; sandbox");
const PLAIN_TEXT: HeaderValue = HeaderValue::from_static("text/plain; charset=utf-8");
const AS_LABELLED: HeaderValue = HeaderValue::from_static("nosniff");
const ASK_AGAIN: HeaderValue = HeaderValue::from_static("no-cache");
const BYTES: HeaderValue = HeaderValue::from_static("bytes");

pub const NOT_IN_A_PATH: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

struct Reading {
    file: Arc<Download>,
    position: u64,
    end: u64,
}

pub async fn download(
    caller: Caller,
    path: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let app = caller.admitted(METHOD)?;
    let Path(path) = path.map_err(|_| ApiError::PathNotFound)?;

    send(&app, Address::parse(&path)?, &headers).await
}

pub async fn klippy_log(caller: Caller, headers: HeaderMap) -> Result<Response, ApiError> {
    let app = caller.admitted(METHOD)?;

    if let Some(log) = app.files().klippers_log()
        && let Ok(file) = app
            .files()
            .run(Pace::Quick, move |files| files.open_klippers_log(&log))
            .await
    {
        return Ok(portion(file, &headers));
    }

    send(&app, Address::parse("logs/klippy.log")?, &headers).await
}

pub async fn moonraker_log(caller: Caller) -> Result<Response, ApiError> {
    let app = caller.admitted(METHOD)?;
    let log = app.host().log().await.ok_or(ApiError::PathNotFound)?;

    let mut response = (guarded(), log).into_response();

    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, PLAIN_TEXT);
    set(
        &mut response,
        header::CONTENT_DISPOSITION,
        attachment(OUR_LOG),
    );

    Ok(response)
}

pub async fn delete(
    caller: Caller,
    path: Result<Path<String>, PathRejection>,
) -> Result<Json<Map<String, Value>>, ApiError> {
    let Path(path) = path.map_err(|_| ApiError::PathNotFound)?;

    let params = Map::from_iter([("path".to_owned(), path.into())]);
    let result = caller
        .into_context()
        .call(DeleteFile::METHOD, params)
        .await?;

    Ok(Json(Map::from_iter([("result".to_owned(), result)])))
}

async fn send(app: &App, address: Address, asked: &HeaderMap) -> Result<Response, ApiError> {
    let file = app
        .files()
        .run(Pace::Quick, move |files| files.open_file(&address))
        .await
        .map_err(|error| match error {
            ApiError::Files(
                FilesError::UnknownRoot(_) | FilesError::Missing(_) | FilesError::NotAFile(_),
            ) => ApiError::PathNotFound,
            error => error,
        })?;

    Ok(portion(file, asked))
}

fn portion(file: Download, asked: &HeaderMap) -> Response {
    if is_unchanged(asked, &file) {
        return described(StatusCode::NOT_MODIFIED, &file, Body::empty());
    }

    let size = file.size();

    let (status, position, end) = match portion_of(asked, &file) {
        Portion::Whole => (StatusCode::OK, 0, size),
        Portion::Part { start, end } => (StatusCode::PARTIAL_CONTENT, start, end),

        Portion::Beyond => {
            let mut response = described(StatusCode::RANGE_NOT_SATISFIABLE, &file, Body::empty());

            set(
                &mut response,
                header::CONTENT_RANGE,
                format!("bytes */{size}"),
            );

            return response;
        }
    };

    let file = Arc::new(file);
    let mut response = described(
        status,
        &file,
        streamed(Reading {
            file: file.clone(),
            position,
            end,
        }),
    );

    let kind = mime_guess::from_path(file.name()).first_or_octet_stream();

    set(&mut response, header::CONTENT_TYPE, kind.to_string());
    set(
        &mut response,
        header::CONTENT_DISPOSITION,
        attachment(file.name()),
    );
    set(
        &mut response,
        header::CONTENT_LENGTH,
        (end - position).to_string(),
    );

    if status == StatusCode::PARTIAL_CONTENT {
        let range = format!("bytes {position}-{}/{size}", end - 1);

        set(&mut response, header::CONTENT_RANGE, range);
    }

    response
}

fn guarded() -> [(HeaderName, HeaderValue); 3] {
    [
        (header::CACHE_CONTROL, ASK_AGAIN),
        (header::CONTENT_SECURITY_POLICY, NOTHING_RUNS_HERE),
        (header::X_CONTENT_TYPE_OPTIONS, AS_LABELLED),
    ]
}

fn described(status: StatusCode, file: &Download, body: Body) -> Response {
    let mut response = (status, [(header::ACCEPT_RANGES, BYTES)], guarded(), body).into_response();

    set(&mut response, header::ETAG, conditions::tag(file));
    set(
        &mut response,
        header::LAST_MODIFIED,
        httpdate::fmt_http_date(file.modified()),
    );

    response
}

fn set(response: &mut Response, name: HeaderName, value: String) {
    if let Ok(value) = HeaderValue::try_from(value) {
        response.headers_mut().insert(name, value);
    }
}

fn attachment(name: &str) -> String {
    let plain = name
        .chars()
        .map(|character| match character {
            '"' | '\\' | '%' => '_',
            ' '..='~' => character,
            _ => '_',
        })
        .collect::<String>();
    let encoded = utf8_percent_encode(name, NOT_IN_A_PATH);

    format!("attachment; filename=\"{plain}\"; filename*=UTF-8''{encoded}")
}

fn streamed(reading: Reading) -> Body {
    Body::from_stream(stream::try_unfold(reading, async |reading| {
        let Reading {
            file,
            position,
            end,
        } = reading;

        if position == end {
            return Ok::<_, io::Error>(None);
        }

        let length = READ_AT_ONCE.min(end - position);
        let source = file.clone();

        let bytes = spawn_blocking(move || {
            source.read_at(position, usize::try_from(length).unwrap_or_default())
        })
        .await
        .map_err(io::Error::other)??;

        let rest = Reading {
            file,
            position: position + length,
            end,
        };

        Ok(Some((bytes, rest)))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hostile_name_stays_inside_the_header() {
        assert_eq!(
            attachment("a\"; filename=evil.html\r\nX: y %41 ł.gcode"),
            "attachment; filename=\"a_; filename=evil.html__X: y _41 _.gcode\"; \
             filename*=UTF-8''a%22%3B%20filename%3Devil.html%0D%0AX%3A%20y%20%2541%20%C5%82.gcode"
        );
    }
}
