use std::borrow::Cow;

use axum::{
    http::{HeaderValue, StatusCode, Uri, header},
    response::{IntoResponse, Response},
};
use rust_embed::RustEmbed;

use crate::ApiError;

const INDEX: &str = "index.html";
const ASK_AGAIN: HeaderValue = HeaderValue::from_static("no-cache");
const API_PREFIXES: [&str; 8] = [
    "access/",
    "api/",
    "klippysocket",
    "machine/",
    "printer/",
    "server/",
    "tiller/",
    "webcam/",
];

const PAGES: [&str; 14] = [
    "bed-mesh",
    "cameras",
    "console",
    "dashboard",
    "edit",
    "files",
    "history",
    "lights",
    "machine",
    "queue",
    "settings",
    "setup",
    "timelapse",
    "viewer",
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

pub fn is_on_the_website(name: &str) -> bool {
    PAGES.contains(&name) || Assets::iter().any(|path| path.split('/').next() == Some(name))
}

fn file(path: &str) -> Option<Response> {
    Assets::get(path).map(|asset| described(path, asset.data))
}

fn described(path: &str, contents: Cow<'static, [u8]>) -> Response {
    let mut response = contents.into_response();

    let kind = mime_guess::from_path(path).first_or_octet_stream();
    let headers = response.headers_mut();

    headers.insert(header::CACHE_CONTROL, ASK_AGAIN);

    if let Ok(kind) = HeaderValue::from_str(kind.as_ref()) {
        headers.insert(header::CONTENT_TYPE, kind);
    }

    response
}

#[cfg(test)]
mod tests {
    use tiller_client::Page;

    use super::*;

    #[test]
    fn every_page_is_on_the_website() {
        assert!(
            Page::ALL
                .into_iter()
                .all(|page| is_on_the_website(page.slug()))
        );
        assert!(is_on_the_website("setup") && is_on_the_website("edit"));
        assert!(!is_on_the_website("webcam"));
    }

    #[test]
    fn what_installs_the_website_says_what_it_is() {
        for (name, expected) in [
            ("manifest.webmanifest", "application/manifest+json"),
            ("service-worker.js", "text/javascript"),
            ("icons/icon-192.png", "image/png"),
        ] {
            let file = described(name, Cow::default());

            assert_eq!(file.headers()[header::CONTENT_TYPE], expected, "{name}");
            assert_eq!(file.headers()[header::CACHE_CONTROL], "no-cache", "{name}");
        }
    }

    #[test]
    fn the_worker_leaves_alone_what_is_the_servers() {
        let worker = include_str!("../../tiller-web/service-worker.js");

        let listed = worker
            .split_once("const OF_THE_SERVER = [")
            .and_then(|(_, rest)| rest.split_once(']'))
            .map(|(list, _)| list.split('"').skip(1).step_by(2).collect::<Vec<_>>())
            .unwrap();

        assert_eq!(listed, API_PREFIXES);
    }

    #[test]
    fn no_cache_on_the_way_keeps_the_website_of_an_older_server() {
        let script = described("tiller_web.js", Cow::default());

        assert_eq!(script.headers()[header::CACHE_CONTROL], "no-cache");
        assert_eq!(script.headers()[header::CONTENT_TYPE], "text/javascript");
    }
}
