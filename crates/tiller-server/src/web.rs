use axum::{
    http::{StatusCode, Uri, header},
    response::{IntoResponse, Response},
};
use rust_embed::RustEmbed;

use crate::ApiError;

const INDEX: &str = "index.html";
const API_PREFIXES: [&str; 7] = [
    "access/",
    "api/",
    "klippysocket",
    "machine/",
    "printer/",
    "server/",
    "tiller/",
];

#[derive(RustEmbed)]
#[folder = "../../dist/web"]
#[allow_missing = true]
struct Assets;

pub async fn asset(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');

    if API_PREFIXES.iter().any(|prefix| path.starts_with(prefix)) {
        return ApiError::PathNotFound.into_response();
    }

    file(path)
        .or_else(|| file(INDEX))
        .unwrap_or_else(|| (StatusCode::NOT_FOUND, "the web app was not built in").into_response())
}

fn file(path: &str) -> Option<Response> {
    let asset = Assets::get(path)?;
    let kind = mime_guess::from_path(path).first_or_octet_stream();

    Some(([(header::CONTENT_TYPE, kind.as_ref())], asset.data).into_response())
}
