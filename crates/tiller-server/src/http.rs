use std::{net::SocketAddr, sync::Arc};

use axum::{
    Json, Router,
    body::Bytes,
    extract::{ConnectInfo, DefaultBodyLimit, Path, RawQuery, State, rejection::BytesRejection},
    http::{HeaderMap, Method, header},
    middleware,
    response::{IntoResponse as _, Response},
    routing::{MethodRouter, any, delete, get, post},
};
use serde_json::{Map, Value};
use tiller_protocol::WEBSOCKET_PATH;

use crate::{
    ApiError, App, Context, Verb,
    access::Moment,
    answered::answering,
    arguments::{Arguments, is_json},
    components, klippy_socket, origin, rpc, socket, web,
};

const JSON_RPC_PATH: &str = "/server/jsonrpc";
const KLIPPY_SOCKET_PATH: &str = "/klippysocket";
const PATHS_KNOWN_AT_CALL_TIME: &str = "/printer/{*endpoint}";

const NAMES_OBJECTS: &str = "printer.objects.";

pub fn router(app: App) -> Router {
    let mut router = Router::new()
        .route(WEBSOCKET_PATH, get(socket::upgrade))
        .route(JSON_RPC_PATH, post(json_rpc))
        .route(KLIPPY_SOCKET_PATH, get(klippy_socket::upgrade))
        .route(PATHS_KNOWN_AT_CALL_TIME, any(serve_what_is_known_now));

    for (route, method) in app.registry().routes() {
        router = router.route(route.path, serve(route.verb, method));
    }

    router
        .merge(components::transfers())
        .fallback(web::asset)
        .method_not_allowed_fallback(async || ApiError::VerbNotAllowed)
        .layer(DefaultBodyLimit::max(app.limits().request_bytes))
        .layer(middleware::from_fn_with_state(app.clone(), origin::guard))
        .with_state(app)
}

fn serve(verb: Verb, method: &'static str) -> MethodRouter<App> {
    let answer = async move |State(app): State<App>,
                             ConnectInfo(address): ConnectInfo<SocketAddr>,
                             RawQuery(query): RawQuery,
                             headers: HeaderMap,
                             body: Result<Bytes, BytesRejection>| {
        answer(app, address, query, headers, &body?, method).await
    };

    match verb {
        Verb::Get => get(answer),
        Verb::Post => post(answer),
        Verb::Delete => delete(answer),
    }
}

async fn answer(
    app: App,
    address: SocketAddr,
    query: Option<String>,
    headers: HeaderMap,
    body: &[u8],
    method: &str,
) -> Result<Json<Map<String, Value>>, ApiError> {
    let query = query.unwrap_or_default();
    let (_answering, answered) = answering();

    let arguments = if method.starts_with(NAMES_OBJECTS) {
        Arguments::read_objects(&query, &headers, body)?
    } else {
        Arguments::read(&query, &headers, body)?
    };

    let context = Context {
        visitor: Arc::new(
            app.access()
                .visitor(address, &headers, &query, Moment::now()),
        ),
        connection: arguments
            .connection_id
            .and_then(|id| app.connections().get(id)),
        app,
        answered,
    };

    let result = context.call(method, arguments.params).await?;

    Ok(Json(Map::from_iter([("result".to_owned(), result)])))
}

async fn serve_what_is_known_now(
    State(app): State<App>,
    ConnectInfo(address): ConnectInfo<SocketAddr>,
    Path(endpoint): Path<String>,
    verb: Method,
    RawQuery(query): RawQuery,
    headers: HeaderMap,
    body: Result<Bytes, BytesRejection>,
) -> Result<Json<Map<String, Value>>, ApiError> {
    let method = format!("printer.{}", endpoint.replace('/', "."));
    let registry = app.registry();

    if registry.find(&method).is_ok() || registry.resolve(&app, &method).is_none() {
        return Err(ApiError::PathNotFound);
    }

    if verb != Method::POST {
        return Err(ApiError::VerbNotAllowed);
    }

    answer(app, address, query, headers, &body?, &method).await
}

async fn json_rpc(
    State(app): State<App>,
    ConnectInfo(address): ConnectInfo<SocketAddr>,
    RawQuery(query): RawQuery,
    headers: HeaderMap,
    body: Result<Bytes, BytesRejection>,
) -> Result<Response, ApiError> {
    if !is_json(&headers) {
        return Err(ApiError::JsonRequired);
    }

    let (_answering, answered) = answering();

    let query = query.unwrap_or_default();
    let visitor = app
        .access()
        .visitor(address, &headers, &query, Moment::now());

    let context = Context {
        app,
        visitor: Arc::new(visitor),
        connection: None,
        answered,
    };

    Ok(match rpc::answer(&context, &body?).await {
        Some(reply) => ([(header::CONTENT_TYPE, "application/json")], reply).into_response(),
        None => ().into_response(),
    })
}
