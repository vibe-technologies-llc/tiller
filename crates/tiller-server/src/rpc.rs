use futures_util::future::join_all;
use serde_json::{Map, Value};
use tiller_protocol::{ErrorCode, RpcError};

use crate::{ApiError, Context};

struct Failure {
    error: RpcError,
    data: Option<Value>,
}

impl Failure {
    fn new(code: ErrorCode, message: &str) -> Self {
        Self {
            error: RpcError {
                code,
                message: message.to_owned(),
            },
            data: None,
        }
    }
}

pub async fn answer(context: &Context, message: &[u8]) -> Option<String> {
    match serde_json::from_slice(message) {
        Ok(Value::Array(requests)) => {
            let answers = requests
                .into_iter()
                .map(|request| answer_one(context, request, message.len()));
            let replies: Vec<Value> = join_all(answers).await.into_iter().flatten().collect();

            (!replies.is_empty()).then(|| Value::Array(replies).to_string())
        }

        Ok(request) => answer_one(context, request, message.len())
            .await
            .map(|reply| reply.to_string()),

        Err(_) => Some(refusal(Value::Null, ErrorCode::PARSE, "Parse error").to_string()),
    }
}

async fn answer_one(context: &Context, request: Value, size: usize) -> Option<Value> {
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

        None => {
            if let Some(connection) = &context.connection {
                context
                    .app
                    .agents()
                    .take_answer(&context.app, connection, &id, request, size);
            }

            return None;
        }
    };

    let outcome = call(context, &method, request.remove("params")).await;

    if let Err(failure) = &outcome {
        tracing::debug!(method, code = failure.error.code.0, "refused a call");
    }

    match outcome {
        Ok(_) if id.is_null() => None,
        Ok(result) => Some(reply(id, "result", result)),
        Err(failure) => Some(failed(id, failure)),
    }
}

async fn call(context: &Context, method: &str, params: Option<Value>) -> Result<Value, Failure> {
    context.handler_of(method)?;

    let params = match params {
        None | Some(Value::Null) => Map::new(),
        Some(Value::Object(params)) => params,

        Some(_) => {
            return Err(Failure::new(ErrorCode::INVALID_PARAMS, "Invalid params:"));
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
    failed(id, Failure::new(code, message))
}

fn failed(id: Value, Failure { error, data }: Failure) -> Value {
    let mut error = Map::from_iter([
        ("code".to_owned(), Value::from(error.code.0)),
        ("message".to_owned(), Value::from(error.message)),
    ]);

    if let Some(data) = data {
        error.insert("data".to_owned(), data);
    }

    reply(id, "error", Value::Object(error))
}

fn reply(id: Value, outcome: &str, value: Value) -> Value {
    Value::Object(Map::from_iter([
        ("jsonrpc".to_owned(), Value::from("2.0")),
        (outcome.to_owned(), value),
        ("id".to_owned(), id),
    ]))
}

impl From<ApiError> for Failure {
    fn from(error: ApiError) -> Self {
        let code = match error.status().as_u16() {
            404 => ErrorCode::METHOD_NOT_FOUND,
            401 => ErrorCode::INVALID_PARAMS,
            status => ErrorCode(i64::from(status)),
        };

        Self {
            error: RpcError {
                code,
                message: error.to_string(),
            },
            data: error.words_of_the_agent().cloned(),
        }
    }
}
