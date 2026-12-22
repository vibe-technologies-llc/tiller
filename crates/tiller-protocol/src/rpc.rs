use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;

use crate::{Call, Notification, NotificationError};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub enum JsonRpc {
    #[default]
    #[serde(rename = "2.0")]
    V2,
}

#[derive(Clone, Debug, Hash, PartialEq, Eq, Deserialize, Serialize)]
#[serde(untagged)]
pub enum Id {
    Number(i64),
    Text(String),
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Request {
    #[serde(default)]
    pub jsonrpc: JsonRpc,
    pub method: String,
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub params: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<Id>,
}

impl Request {
    pub fn of<C: Call>(call: &C, id: Id) -> Result<Self, serde_json::Error> {
        Ok(Self {
            jsonrpc: JsonRpc::V2,
            method: C::METHOD.to_owned(),
            params: serde_json::to_value(call)?,
            id: Some(id),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(transparent)]
pub struct ErrorCode(pub i64);

impl ErrorCode {
    pub const PARSE: Self = Self(-32700);
    pub const INVALID_REQUEST: Self = Self(-32600);
    pub const METHOD_NOT_FOUND: Self = Self(-32601);
    pub const INVALID_PARAMS: Self = Self(-32602);
    pub const INTERNAL: Self = Self(-32603);
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Error, Serialize)]
#[error("{message} (code {})", code.0)]
pub struct RpcError {
    pub code: ErrorCode,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Response {
    #[serde(default)]
    pub jsonrpc: JsonRpc,
    #[serde(flatten)]
    pub outcome: Outcome,
    pub id: Option<Id>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Result(Value),
    Error(RpcError),
}

impl Response {
    pub fn new(id: Option<Id>, outcome: Result<Value, RpcError>) -> Self {
        Self {
            jsonrpc: JsonRpc::V2,
            outcome: match outcome {
                Ok(value) => Outcome::Result(value),
                Err(error) => Outcome::Error(error),
            },
            id,
        }
    }

    pub fn into_result(self) -> Result<Value, RpcError> {
        match self.outcome {
            Outcome::Result(value) => Ok(value),
            Outcome::Error(error) => Err(error),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Incoming {
    Response(Response),
    Notification(Notification),
}

#[derive(Debug, Error)]
pub enum IncomingError {
    #[error("the frame is not a json-rpc message")]
    Malformed(#[source] serde_json::Error),
    #[error("the notification could not be read")]
    Notification(#[from] NotificationError),
}

impl Incoming {
    pub fn parse(text: &str) -> Result<Self, IncomingError> {
        let value: Value = serde_json::from_str(text).map_err(IncomingError::Malformed)?;

        if value.get("method").is_some() {
            let request: Request =
                serde_json::from_value(value).map_err(IncomingError::Malformed)?;

            return Ok(Self::Notification(Notification::read(
                &request.method,
                request.params,
            )?));
        }

        serde_json::from_value(value)
            .map(Self::Response)
            .map_err(IncomingError::Malformed)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::calls::printer::RunGcode;

    #[test]
    fn a_call_becomes_the_request_moonraker_clients_send() {
        let call = RunGcode {
            script: "G28".to_owned(),
        };

        let request = Request::of(&call, Id::Number(7)).unwrap();

        assert_eq!(
            serde_json::to_value(request).unwrap(),
            json!({
                "jsonrpc": "2.0",
                "method": "printer.gcode.script",
                "params": {"script": "G28"},
                "id": 7
            })
        );
    }

    #[test]
    fn responses_carry_a_result_or_an_error_beside_the_id() {
        let failed = Response::new(
            Some(Id::Text("a".to_owned())),
            Err(RpcError {
                code: ErrorCode::METHOD_NOT_FOUND,
                message: "Method not found".to_owned(),
            }),
        );
        let text = serde_json::to_string(&failed).unwrap();

        assert_eq!(
            serde_json::from_str::<Value>(&text).unwrap(),
            json!({
                "jsonrpc": "2.0",
                "error": {"code": -32601, "message": "Method not found"},
                "id": "a"
            })
        );
        assert_eq!(Incoming::parse(&text).unwrap(), Incoming::Response(failed));
    }
}
