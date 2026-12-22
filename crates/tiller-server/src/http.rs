use std::collections::BTreeMap;

use axum::{
    Json, Router,
    extract::{Query, State},
    routing::{MethodRouter, delete, get, post},
};
use serde_json::{Value, json};

use crate::{ApiError, App, Verb, web};

pub fn router(app: App) -> Router {
    let mut router = Router::new();

    for endpoint in app.registry().endpoints() {
        if let Some(route) = endpoint.route {
            router = router.route(route.path, serve(route.verb, endpoint.method));
        }
    }

    router.fallback(web::asset).with_state(app)
}

fn serve(verb: Verb, method: &'static str) -> MethodRouter<App> {
    let answer = move |State(app): State<App>, Query(query): Query<BTreeMap<String, Value>>| async move {
        let result = app.call(method, json!(query)).await?;

        Ok::<_, ApiError>(Json(json!({"result": result})))
    };

    match verb {
        Verb::Get => get(answer),
        Verb::Post => post(answer),
        Verb::Delete => delete(answer),
    }
}

#[cfg(test)]
mod tests {
    use axum::{
        body::{Body, to_bytes},
        http::{Request, StatusCode},
    };
    use tiller_config::Config;
    use tower::ServiceExt as _;

    use super::*;

    async fn ask(path: &str) -> (StatusCode, Value) {
        let router = router(App::new(Config::default()).unwrap());
        let request = Request::get(path).body(Body::empty()).unwrap();

        let response = router.oneshot(request).await.unwrap();
        let status = response.status();
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();

        (status, serde_json::from_slice(&body).unwrap_or_default())
    }

    #[tokio::test]
    async fn a_reply_is_wrapped_in_a_result_as_moonraker_wraps_it() {
        let (status, body) = ask("/server/info").await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["result"]["klippy_state"], "disconnected");
    }

    #[tokio::test]
    async fn an_unknown_api_path_is_not_answered_with_the_web_app() {
        let (status, _) = ask("/server/nothing").await;

        assert_eq!(status, StatusCode::NOT_FOUND);
    }
}
