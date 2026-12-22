use futures_util::future::join_all;
use serde_json::{Map, Value};
use tiller_protocol::{ErrorCode, RpcError};

use crate::{ApiError, Context};

pub async fn answer(context: &Context, message: &[u8]) -> Option<String> {
    match serde_json::from_slice(message) {
        Ok(Value::Array(requests)) => {
            let answers = requests
                .into_iter()
                .map(|request| answer_one(context, request));
            let replies: Vec<Value> = join_all(answers).await.into_iter().flatten().collect();

            (!replies.is_empty()).then(|| Value::Array(replies).to_string())
        }

        Ok(request) => answer_one(context, request)
            .await
            .map(|reply| reply.to_string()),

        Err(_) => Some(refusal(Value::Null, ErrorCode::PARSE, "Parse error").to_string()),
    }
}

async fn answer_one(context: &Context, request: Value) -> Option<Value> {
    let Value::Object(mut request) = request else {
        return Some(invalid_request(Value::Null));
    };

    let id = request.remove("id").unwrap_or_default();

    if request.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return Some(invalid_request(id));
    }

    let method = match request.remove("method") {
        Some(Value::String(method)) => method,
        Some(_) => return Some(invalid_request(id)),
        None => return None,
    };

    let outcome = call(context, &method, request.remove("params")).await;

    if let Err(error) = &outcome {
        tracing::debug!(method, code = error.code.0, "refused a call");
    }

    match outcome {
        Ok(_) if id.is_null() => None,
        Ok(result) => Some(reply(id, "result", result)),
        Err(error) => Some(failure(id, error)),
    }
}

async fn call(context: &Context, method: &str, params: Option<Value>) -> Result<Value, RpcError> {
    context.app.registry().find(method)?;

    let params = match params {
        None | Some(Value::Null) => Map::new(),
        Some(Value::Object(params)) => params,

        Some(_) => {
            return Err(RpcError {
                code: ErrorCode::INVALID_PARAMS,
                message: "Invalid params:".to_owned(),
            });
        }
    };

    let _running = match &context.connection {
        Some(connection) => connection.claim(method)?,
        None => None,
    };

    Ok(context.clone().call(method, params).await?)
}

fn invalid_request(id: Value) -> Value {
    refusal(id, ErrorCode::INVALID_REQUEST, "Invalid Request")
}

fn refusal(id: Value, code: ErrorCode, message: &str) -> Value {
    failure(
        id,
        RpcError {
            code,
            message: message.to_owned(),
        },
    )
}

fn failure(id: Value, error: RpcError) -> Value {
    let error = Map::from_iter([
        ("code".to_owned(), Value::from(error.code.0)),
        ("message".to_owned(), Value::from(error.message)),
    ]);

    reply(id, "error", Value::Object(error))
}

fn reply(id: Value, outcome: &str, value: Value) -> Value {
    Value::Object(Map::from_iter([
        ("jsonrpc".to_owned(), Value::from("2.0")),
        (outcome.to_owned(), value),
        ("id".to_owned(), id),
    ]))
}

impl From<ApiError> for RpcError {
    fn from(error: ApiError) -> Self {
        let code = match error.status().as_u16() {
            404 => ErrorCode::METHOD_NOT_FOUND,
            401 => ErrorCode::INVALID_PARAMS,
            status => ErrorCode(i64::from(status)),
        };

        Self {
            code,
            message: error.to_string(),
        }
    }
}
