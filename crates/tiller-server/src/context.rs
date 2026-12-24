use std::{panic::AssertUnwindSafe, sync::Arc};

use futures_util::FutureExt as _;
use serde_json::{Map, Value, json};
use tiller_protocol::{
    Call as _,
    calls::printer::{EmergencyStop, StartPrint},
};
use tokio::{
    sync::{OwnedSemaphorePermit, Semaphore},
    time::timeout,
};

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
    pub(crate) places: Option<Arc<Semaphore>>,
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

    pub(crate) fn claim(&self, method: &str) -> Result<Option<OwnedSemaphorePermit>, ApiError> {
        match (&self.connection, &self.places) {
            (Some(connection), _) => connection.claim(method),
            (None, Some(places)) if method != EmergencyStop::METHOD => places
                .clone()
                .try_acquire_owned()
                .map(Some)
                .map_err(|_| ApiError::TooManyCalls),
            (None, _) => Ok(None),
        }
    }

    pub fn username(&self) -> Option<String> {
        self.app
            .access()
            .user_behind(&self.visitor)
            .ok()
            .map(|user| user.username)
    }

    pub async fn start_printing(self, file: &str) -> Result<(), ApiError> {
        let longest = self.app.limits().start_answer;
        let params = Map::from_iter([("filename".to_owned(), json!(file))]);

        let start = tokio::spawn(async move {
            self.call(StartPrint::METHOD, params)
                .await
                .inspect_err(|error| tracing::warn!(%error, "a file sent was not printed"))
        });

        match timeout(longest, start).await {
            Ok(answered) => answered
                .map_err(|_| ApiError::HandlerPanicked)?
                .map(|_done| ()),
            Err(_still_with_klipper) => Ok(()),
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
