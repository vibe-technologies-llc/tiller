use axum::{
    Json,
    extract::rejection::BytesRejection,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::json;
use thiserror::Error;
use tiller_klippy::KlippyError;
use tiller_store::StoreError;

use crate::params::ParamsError;

#[derive(Debug, Error)]
pub enum ApiError {
    #[error("Not Found")]
    PathNotFound,
    #[error("Method Not Allowed")]
    VerbNotAllowed,
    #[error("Method not found")]
    MethodNotFound,
    #[error("Method not found for transport HTTP")]
    ConnectionNeeded,
    #[error(transparent)]
    Params(#[from] ParamsError),
    #[error("Error Parsing Request Arguments. Is the Content-Type correct?")]
    UnreadableArguments,
    #[error("Invalid content type, application/json required")]
    JsonRequired,
    #[error(transparent)]
    Body(#[from] BytesRejection),
    #[error("Unauthorized")]
    Unauthorized,
    #[error("Cross origin requests not allowed")]
    ForeignOrigin,
    #[error("Invalid Client Type: {0}")]
    InvalidClientType(String),
    #[error("Connection already identified: {name}")]
    AlreadyIdentified { name: String },
    #[error("Too many requests at once")]
    TooManyCalls,
    #[error("Maximum Number of Websocket Connections Reached")]
    TooManyConnections,
    #[error("Internal Server Error")]
    HandlerPanicked,
    #[error("Internal Server Error")]
    UnwritableReply(#[source] serde_json::Error),
    #[error(transparent)]
    Klippy(#[from] KlippyError),
    #[error(transparent)]
    Store(#[from] StoreError),
}

impl ApiError {
    pub fn status(&self) -> StatusCode {
        match self {
            Self::PathNotFound | Self::MethodNotFound | Self::ConnectionNeeded => {
                StatusCode::NOT_FOUND
            }

            Self::Params(_)
            | Self::UnreadableArguments
            | Self::JsonRequired
            | Self::InvalidClientType(_)
            | Self::AlreadyIdentified { .. }
            | Self::Klippy(KlippyError::Refused { .. }) => StatusCode::BAD_REQUEST,

            Self::HandlerPanicked | Self::UnwritableReply(_) | Self::Store(_) => {
                StatusCode::INTERNAL_SERVER_ERROR
            }

            Self::VerbNotAllowed => StatusCode::METHOD_NOT_ALLOWED,
            Self::Body(rejection) => rejection.status(),
            Self::Unauthorized => StatusCode::UNAUTHORIZED,
            Self::ForeignOrigin => StatusCode::FORBIDDEN,
            Self::TooManyCalls => StatusCode::TOO_MANY_REQUESTS,
            Self::TooManyConnections | Self::Klippy(_) => StatusCode::SERVICE_UNAVAILABLE,
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = self.status();
        let body = json!({"error": {"code": status.as_u16(), "message": self.to_string()}});

        (status, Json(body)).into_response()
    }
}
