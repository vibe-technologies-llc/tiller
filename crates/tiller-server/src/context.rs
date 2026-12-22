use std::{panic::AssertUnwindSafe, sync::Arc};

use futures_util::FutureExt as _;
use serde_json::{Map, Value};

use crate::{
    ApiError, App, Connection, Handler,
    access::{Purpose, Visitor},
    answered::Answered,
    detached::{Started, start_in_turn},
};

#[derive(Clone)]
pub struct Context {
    pub app: App,
    pub visitor: Arc<Visitor>,
    pub connection: Option<Arc<Connection>>,
    pub answered: Answered,
}

impl Context {
    pub fn handler_of(&self, method: &str) -> Result<Handler, ApiError> {
        match self.app.registry().find(method) {
            Ok(endpoint) if endpoint.connections_only && self.connection.is_none() => {
                Err(ApiError::ConnectionNeeded)
            }

            Ok(endpoint) => Ok(endpoint.handler.clone()),
            Err(error) => self.app.registry().resolve(&self.app, method).ok_or(error),
        }
    }

    pub async fn call(self, method: &str, params: Map<String, Value>) -> Result<Value, ApiError> {
        let handler = self.handler_of(method)?;

        self.app
            .access()
            .admit(&self.visitor, Purpose::Call(method))?;

        let answer = AssertUnwindSafe(handler(self, params)).catch_unwind();

        let outcome = match start_in_turn(answer).await {
            Started::Finished(outcome) => outcome.ok(),
            Started::Running(answer) => answer.await.ok().and_then(Result::ok),
        };

        outcome.unwrap_or_else(|| {
            tracing::error!(method, "the handler panicked");

            Err(ApiError::HandlerPanicked)
        })
    }
}
