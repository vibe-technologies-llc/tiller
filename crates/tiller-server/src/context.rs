use std::{panic::AssertUnwindSafe, sync::Arc};

use futures_util::FutureExt as _;
use serde_json::{Map, Value};

use crate::{
    ApiError, App, Connection,
    access::{Purpose, Visitor},
    detached::{Started, start_in_turn},
};

#[derive(Clone)]
pub struct Context {
    pub app: App,
    pub visitor: Arc<Visitor>,
    pub connection: Option<Arc<Connection>>,
}

impl Context {
    pub async fn call(self, method: &str, params: Map<String, Value>) -> Result<Value, ApiError> {
        let app = self.app.clone();
        let endpoint = app.registry().find(method)?;

        if endpoint.connections_only && self.connection.is_none() {
            return Err(ApiError::ConnectionNeeded);
        }

        app.access().admit(&self.visitor, Purpose::Call(method))?;

        let answer = AssertUnwindSafe((endpoint.handler)(self, params)).catch_unwind();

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
