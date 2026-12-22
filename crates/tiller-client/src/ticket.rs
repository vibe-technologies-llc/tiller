use std::sync::{Arc, OnceLock};

use serde::de::DeserializeOwned;
use serde_json::Value;
use thiserror::Error;
use tiller_protocol::RpcError;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct CallId(pub(crate) i64);

#[derive(Clone, Debug, Error)]
pub enum CallError {
    #[error("{}", .0.message)]
    Refused(RpcError),
    #[error("the connection was lost before the answer came")]
    Lost,
    #[error("the server answered {method} in a shape this app does not know")]
    Unexpected {
        method: &'static str,
        #[source]
        source: Arc<serde_json::Error>,
    },
}

#[derive(Debug)]
pub struct Ticket<R> {
    id: CallId,
    slot: Arc<OnceLock<Result<R, CallError>>>,
}

impl<R> Ticket<R> {
    pub fn id(&self) -> CallId {
        self.id
    }

    pub fn is_waiting(&self) -> bool {
        self.slot.get().is_none()
    }

    pub fn outcome(&self) -> Option<&Result<R, CallError>> {
        self.slot.get()
    }
}

impl<R> Clone for Ticket<R> {
    fn clone(&self) -> Self {
        Self {
            id: self.id,
            slot: Arc::clone(&self.slot),
        }
    }
}

pub(crate) trait Settle: Send + Sync {
    fn method(&self) -> &'static str;

    fn settle(self: Box<Self>, answer: Result<Value, CallError>) -> Option<CallError>;
}

struct Slot<R> {
    method: &'static str,
    slot: Arc<OnceLock<Result<R, CallError>>>,
}

impl<R: DeserializeOwned + Send + Sync> Settle for Slot<R> {
    fn method(&self) -> &'static str {
        self.method
    }

    fn settle(self: Box<Self>, answer: Result<Value, CallError>) -> Option<CallError> {
        let outcome = answer.and_then(|value| {
            serde_json::from_value(value).map_err(|source| CallError::Unexpected {
                method: self.method,
                source: Arc::new(source),
            })
        });
        let problem = outcome.as_ref().err().cloned();

        self.slot.get_or_init(|| outcome);
        problem
    }
}

pub(crate) fn issue<R>(id: CallId, method: &'static str) -> (Ticket<R>, Box<dyn Settle>)
where
    R: DeserializeOwned + Send + Sync + 'static,
{
    let slot = Arc::new(OnceLock::new());
    let ticket = Ticket {
        id,
        slot: Arc::clone(&slot),
    };

    (ticket, Box::new(Slot { method, slot }))
}
