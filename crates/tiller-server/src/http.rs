use std::{net::SocketAddr, sync::Arc};

use axum::{
    Json, Router,
    body::Bytes,
    extract::{ConnectInfo, DefaultBodyLimit, RawQuery, State, rejection::BytesRejection},
    http::{HeaderMap, header},
    middleware,
    response::{IntoResponse as _, Response},
    routing::{MethodRouter, delete, get, post},
};
use serde_json::Map;
use tiller_protocol::WEBSOCKET_PATH;

use crate::{
    ApiError, App, Context, Verb,
    access::Visitor,
    arguments::{Arguments, is_json},
    components, origin, rpc, socket, web,
};

const JSON_RPC_PATH: &str = "/server/jsonrpc";

pub fn router(app: App) -> Router {
    let mut router = Router::new()
        .route(WEBSOCKET_PATH, get(socket::upgrade))
        .route(JSON_RPC_PATH, post(json_rpc));

    for endpoint in app.registry().endpoints() {
        if let Some(route) = endpoint.route {
            router = router.route(route.path, serve(route.verb, endpoint.method));
        }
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
        let query = query.unwrap_or_default();
        let arguments = Arguments::read(&query, &headers, &body?)?;

        let context = Context {
            visitor: Arc::new(Visitor::new(address, headers, &query)),
            connection: arguments
                .connection_id
                .and_then(|id| app.connections().get(id)),
            app,
        };

        let result = context.call(method, arguments.params).await?;

        Ok::<_, ApiError>(Json(Map::from_iter([("result".to_owned(), result)])))
    };

    match verb {
        Verb::Get => get(answer),
        Verb::Post => post(answer),
        Verb::Delete => delete(answer),
    }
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

    let context = Context {
        app,
        visitor: Arc::new(Visitor::new(address, headers, &query.unwrap_or_default())),
        connection: None,
    };

    Ok(match rpc::answer(&context, &body?).await {
        Some(reply) => ([(header::CONTENT_TYPE, "application/json")], reply).into_response(),
        None => ().into_response(),
    })
}
