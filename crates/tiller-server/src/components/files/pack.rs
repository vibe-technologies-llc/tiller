mod outlet;
mod waiting;

use std::time::{Instant, SystemTime};

use axum::{
    body::Body,
    extract::{Path, State, rejection::PathRejection},
    http::{HeaderValue, header},
    response::{IntoResponse as _, Response},
};
use futures_util::stream;
use tiller_files::{Address, default_archive_name};
use tiller_protocol::{
    Call as _, Secret,
    calls::files::{PackFiles, PackedFiles},
};
use tokio::{sync::mpsc, task::spawn_blocking};

pub use self::waiting::Packs;
use self::{
    outlet::{Outlet, PIECES_AHEAD},
    waiting::Selection,
};
use super::download::attachment;
use crate::{ApiError, App, Context, access::Purpose, api_error::in_full, files::Pace};

pub const PACKED: &str = "/tiller/files/packed/";

const A_ZIP: HeaderValue = HeaderValue::from_static("application/zip");
const NEVER_KEPT: HeaderValue = HeaderValue::from_static("no-store");
const NOTHING_RUNS_HERE: HeaderValue = HeaderValue::from_static("default-src 'none'; sandbox");
const AS_LABELLED: HeaderValue = HeaderValue::from_static("nosniff");

pub async fn pack(context: Context, asked: PackFiles) -> Result<PackedFiles, ApiError> {
    let app = &context.app;
    let most = app.limits().packed_items;

    if asked.items.len() > most {
        return Err(ApiError::TooManyToPack(most));
    }

    let items = asked
        .items
        .iter()
        .map(|item| Address::parse(item))
        .collect::<Result<Vec<_>, _>>()?;

    let items = app
        .files()
        .run(Pace::Quick, move |files| {
            files.check_selection(&items)?;

            Ok(items)
        })
        .await?;

    let filename = default_archive_name(SystemTime::now());
    let selection = Selection {
        items,
        filename: filename.clone(),
        visitor: context.visitor,
    };
    let secret = app.packs().keep(selection, Instant::now())?;

    Ok(PackedFiles {
        path: Secret::new(format!("{PACKED}{}", secret.reveal())),
        filename,
    })
}

pub async fn download(
    State(app): State<App>,
    secret: Result<Path<String>, PathRejection>,
) -> Result<Response, ApiError> {
    let secret = shown(secret)?;
    let (selection, turn) = app
        .packs()
        .take(&secret, Instant::now(), |selection| admit(&app, selection))?;

    let (sender, receiver) = mpsc::channel(PIECES_AHEAD);
    let outlet = Outlet::new(sender, app.limits().packed_stall);
    let files = app.files().all().clone();
    let items = selection.items;

    spawn_blocking(move || {
        let _turn = turn;
        let mut outlet = outlet;

        let packed = files.stream_archive(&items, &mut outlet);

        match packed {
            Ok(()) => outlet.end_whole(),

            Err(error) if outlet.is_left() => {
                tracing::debug!(why = in_full(&error), "an archive is not wanted any more");
            }

            Err(error) => tracing::warn!(why = in_full(&error), "an archive was broken off"),
        }
    });

    let body = Body::from_stream(stream::try_unfold(receiver, outlet::next_part));

    Ok(described(&selection.filename, body))
}

pub async fn peek(
    State(app): State<App>,
    secret: Result<Path<String>, PathRejection>,
) -> Result<Response, ApiError> {
    let secret = shown(secret)?;
    let filename = app
        .packs()
        .peek(&secret, Instant::now(), |selection| admit(&app, selection))?;
    let nothing = stream::empty::<Result<Vec<u8>, std::io::Error>>();

    Ok(described(&filename, Body::from_stream(nothing)))
}

fn shown(secret: Result<Path<String>, PathRejection>) -> Result<Secret, ApiError> {
    let Path(secret) = secret.map_err(|_| ApiError::PathNotFound)?;

    Ok(Secret::new(secret))
}

fn admit(app: &App, selection: &Selection) -> Result<(), ApiError> {
    app.access()
        .admit(&selection.visitor, Purpose::Call(PackFiles::METHOD))?;

    Ok(())
}

fn described(filename: &str, body: Body) -> Response {
    let mut response = (
        [
            (header::CONTENT_TYPE, A_ZIP),
            (header::CACHE_CONTROL, NEVER_KEPT),
            (header::CONTENT_SECURITY_POLICY, NOTHING_RUNS_HERE),
            (header::X_CONTENT_TYPE_OPTIONS, AS_LABELLED),
        ],
        body,
    )
        .into_response();

    if let Ok(disposition) = HeaderValue::try_from(attachment(filename)) {
        response
            .headers_mut()
            .insert(header::CONTENT_DISPOSITION, disposition);
    }

    response
}
