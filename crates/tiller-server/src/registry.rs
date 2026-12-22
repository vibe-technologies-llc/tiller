use std::{collections::HashMap, future::Future, pin::Pin, sync::Arc};

use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};
use thiserror::Error;

use crate::{ApiError, App};

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Verb {
    Get,
    Post,
    Delete,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub struct Route {
    pub verb: Verb,
    pub path: &'static str,
}

type Answer = Pin<Box<dyn Future<Output = Result<Value, ApiError>> + Send>>;

pub type Handler = Arc<dyn Fn(App, Value) -> Answer + Send + Sync>;

#[derive(Clone)]
pub struct Endpoint {
    pub method: &'static str,
    pub route: Option<Route>,
    pub handler: Handler,
}

#[derive(Debug, PartialEq, Eq, Error)]
pub enum RegistryError {
    #[error("{0} is registered twice")]
    MethodTaken(&'static str),
    #[error("{} is served twice", .0.path)]
    RouteTaken(Route),
}

#[derive(Default)]
pub struct Registry {
    by_method: HashMap<&'static str, Endpoint>,
    by_route: HashMap<Route, &'static str>,
}

impl Registry {
    pub fn add<P, R, F, Fut>(
        &mut self,
        method: &'static str,
        route: Option<Route>,
        handler: F,
    ) -> Result<(), RegistryError>
    where
        P: DeserializeOwned + Send + 'static,
        R: Serialize,
        F: Fn(App, P) -> Fut + Clone + Send + Sync + 'static,
        Fut: Future<Output = Result<R, ApiError>> + Send + 'static,
    {
        if self.by_method.contains_key(method) {
            return Err(RegistryError::MethodTaken(method));
        }

        if let Some(route) = route
            && self.by_route.insert(route, method).is_some()
        {
            return Err(RegistryError::RouteTaken(route));
        }

        let handler: Handler = Arc::new(move |app, params| {
            let handler = handler.clone();

            Box::pin(async move {
                let params = serde_json::from_value(or_no_params(params))?;
                let reply = handler(app, params).await?;

                Ok(serde_json::to_value(reply)?)
            })
        });

        self.by_method.insert(
            method,
            Endpoint {
                method,
                route,
                handler,
            },
        );

        Ok(())
    }

    pub fn endpoints(&self) -> impl Iterator<Item = &Endpoint> {
        self.by_method.values()
    }

    pub async fn call(&self, app: App, method: &str, params: Value) -> Result<Value, ApiError> {
        let endpoint = self.by_method.get(method).ok_or(ApiError::MethodNotFound)?;

        (endpoint.handler)(app, params).await
    }
}

fn or_no_params(params: Value) -> Value {
    if params.is_null() {
        Value::Object(Map::new())
    } else {
        params
    }
}
