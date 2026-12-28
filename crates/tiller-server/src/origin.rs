use axum::{
    extract::{Request, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use tiller_config::OriginPattern;

use crate::{ApiError, App, Moment, components::PACKED, hosts};

const METHODS: HeaderValue = HeaderValue::from_static("GET, POST, PUT, DELETE, OPTIONS");
const HEADERS: HeaderValue = HeaderValue::from_static(
    "Origin, Accept, Content-Type, X-Requested-With, X-CRSF-Token, Authorization, \
     X-Access-Token, X-Api-Key",
);

const ASKS_FOR_PRIVATE_NETWORK: &str = "access-control-request-private-network";
const ALLOWS_PRIVATE_NETWORK: &str = "access-control-allow-private-network";

pub async fn guard(State(app): State<App>, mut request: Request, next: Next) -> Response {
    let config = app.config();
    let public = config.cloudflare.as_ref().map(|section| &section.host);

    if let Err(refused) =
        hosts::refuse_unknown(request.headers(), &config.server.allowed_hosts, public)
    {
        tracing::warn!(error = %refused, "refused a request");

        return refused.into_response();
    }

    if let Some(door) = app
        .cloudflare_door()
        .filter(|door| door.is_asked_for(request.headers()))
    {
        match door.vouches_for(request.headers(), Moment::now()).await {
            Ok(voucher) => {
                request.extensions_mut().insert(voucher);
            }

            Err(refused) => {
                tracing::warn!(error = %refused, "refused a request at the door to cloudflare");

                return ApiError::from(refused).into_response();
            }
        }
    }

    let headers = request.headers();

    let Some(origin) = headers.get(header::ORIGIN).cloned() else {
        return next.run(request).await;
    };

    if !is_listed(&config.server.allowed_origins, &origin) {
        return if is_same_origin(&origin, headers) {
            next.run(request).await
        } else {
            tracing::warn!(
                ?origin,
                path = fit_for_the_log(request.uri().path()),
                "refused a foreign origin"
            );

            ApiError::ForeignOrigin.into_response()
        };
    }

    let mut response = if is_preflight(&request) {
        preflight(headers)
    } else {
        next.run(request).await
    };

    let headers = response.headers_mut();

    headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin);
    headers.append(header::VARY, HeaderValue::from_static("origin"));

    response
}

fn is_listed(allowed: &[OriginPattern], origin: &HeaderValue) -> bool {
    origin
        .to_str()
        .is_ok_and(|origin| allowed.iter().any(|pattern| pattern.matches(origin)))
}

fn is_same_origin(origin: &HeaderValue, headers: &HeaderMap) -> bool {
    let site = origin
        .to_str()
        .ok()
        .and_then(|origin| origin.split_once("://"))
        .map(|(_, site)| site);
    let host = headers
        .get(header::HOST)
        .and_then(|host| host.to_str().ok());

    site.zip(host)
        .is_some_and(|(site, host)| site.eq_ignore_ascii_case(host))
}

fn fit_for_the_log(path: &str) -> &str {
    if path.starts_with(PACKED) {
        PACKED
    } else {
        path
    }
}

fn is_preflight(request: &Request) -> bool {
    request.method() == Method::OPTIONS
        && request
            .headers()
            .contains_key(header::ACCESS_CONTROL_REQUEST_METHOD)
}

fn preflight(asked: &HeaderMap) -> Response {
    let mut response = StatusCode::NO_CONTENT.into_response();

    let headers = response.headers_mut();

    headers.insert(header::ACCESS_CONTROL_ALLOW_METHODS, METHODS);
    headers.insert(header::ACCESS_CONTROL_ALLOW_HEADERS, HEADERS);

    if asked
        .get(ASKS_FOR_PRIVATE_NETWORK)
        .is_some_and(|asks| asks == "true")
    {
        headers.insert(ALLOWS_PRIVATE_NETWORK, HeaderValue::from_static("true"));
    }

    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_secret_of_a_packed_archive_stays_out_of_the_log() {
        let asked = format!("{PACKED}c2VjcmV0");

        assert_eq!(fit_for_the_log(&asked), PACKED);
        assert_eq!(fit_for_the_log("/server/info"), "/server/info");
    }
}
