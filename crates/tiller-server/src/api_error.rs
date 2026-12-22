use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::json;
use thiserror::Error;
use tiller_klippy::KlippyError;
use tiller_protocol::{ErrorCode, RpcError};
use tiller_store::StoreError;

#[derive(Debug, Error)]
pub enum ApiError {
    #[error("Method not found")]
    MethodNotFound,
    #[error("Invalid parameters: {0}")]
    InvalidParams(#[from] serde_json::Error),
    #[error(transparent)]
    Klippy(#[from] KlippyError),
    #[error(transparent)]
    Store(#[from] StoreError),
}

impl ApiError {
    pub fn status(&self) -> StatusCode {
        match self {
            Self::MethodNotFound => StatusCode::NOT_FOUND,

            Self::InvalidParams(_) | Self::Klippy(KlippyError::Refused { .. }) => {
                StatusCode::BAD_REQUEST
            }

            Self::Klippy(_) => StatusCode::SERVICE_UNAVAILABLE,
            Self::Store(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}

impl From<ApiError> for RpcError {
    fn from(error: ApiError) -> Self {
        let code = match &error {
            ApiError::MethodNotFound => ErrorCode::METHOD_NOT_FOUND,
            ApiError::InvalidParams(_) => ErrorCode::INVALID_PARAMS,

            ApiError::Klippy(_) | ApiError::Store(_) => {
                ErrorCode(i64::from(error.status().as_u16()))
            }
        };

        Self {
            code,
            message: error.to_string(),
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
