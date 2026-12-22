use std::{collections::HashMap, future::Future, pin::Pin, sync::Arc};

use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};
use thiserror::Error;

use crate::{ApiError, App, Connection, Context, params};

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

impl Route {
    pub const fn get(path: &'static str) -> Self {
        Self {
            verb: Verb::Get,
            path,
        }
    }

    pub const fn post(path: &'static str) -> Self {
        Self {
            verb: Verb::Post,
            path,
        }
    }

    pub const fn delete(path: &'static str) -> Self {
        Self {
            verb: Verb::Delete,
            path,
        }
    }
}

type Answer = Pin<Box<dyn Future<Output = Result<Value, ApiError>> + Send>>;

pub type Handler = Arc<dyn Fn(Context, Map<String, Value>) -> Answer + Send + Sync>;

pub type Resolver = fn(&App, &str) -> Option<Handler>;

#[derive(Clone)]
pub struct Endpoint {
    pub method: &'static str,
    pub route: Option<Route>,
    pub connections_only: bool,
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
    resolvers: Vec<Resolver>,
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
        F: Fn(Context, P) -> Fut + Clone + Send + Sync + 'static,
        Fut: Future<Output = Result<R, ApiError>> + Send + 'static,
    {
        self.insert(Endpoint {
            method,
            route,
            connections_only: false,
            handler: Arc::new(move |context, params| {
                let handler = handler.clone();

                Box::pin(async move {
                    let reply = handler(context, params::read(params)?).await?;

                    serde_json::to_value(reply).map_err(ApiError::UnwritableReply)
                })
            }),
        })
    }

    pub fn add_for_connections<P, R, F, Fut>(
        &mut self,
        method: &'static str,
        handler: F,
    ) -> Result<(), RegistryError>
    where
        P: DeserializeOwned + Send + 'static,
        R: Serialize,
        F: Fn(Context, Arc<Connection>, P) -> Fut + Clone + Send + Sync + 'static,
        Fut: Future<Output = Result<R, ApiError>> + Send + 'static,
    {
        self.insert(Endpoint {
            method,
            route: None,
            connections_only: true,
            handler: Arc::new(move |context, params| {
                let handler = handler.clone();

                Box::pin(async move {
                    let connection = context
                        .connection
                        .clone()
                        .ok_or(ApiError::ConnectionNeeded)?;
                    let reply = handler(context, connection, params::read(params)?).await?;

                    serde_json::to_value(reply).map_err(ApiError::UnwritableReply)
                })
            }),
        })
    }

    pub fn serve_also_at(
        &mut self,
        method: &'static str,
        route: Route,
    ) -> Result<(), RegistryError> {
        match self.by_route.insert(route, method) {
            Some(_) => Err(RegistryError::RouteTaken(route)),
            None => Ok(()),
        }
    }

    pub fn resolve_at_call_time(&mut self, resolver: Resolver) {
        self.resolvers.push(resolver);
    }

    fn insert(&mut self, endpoint: Endpoint) -> Result<(), RegistryError> {
        let Endpoint { method, route, .. } = endpoint;

        if self.by_method.contains_key(method) {
            return Err(RegistryError::MethodTaken(method));
        }

        if let Some(route) = route {
            self.serve_also_at(method, route)?;
        }

        self.by_method.insert(method, endpoint);

        Ok(())
    }

    pub fn routes(&self) -> impl Iterator<Item = (Route, &'static str)> {
        self.by_route
            .iter()
            .map(|(route, method)| (*route, *method))
    }

    pub fn find(&self, method: &str) -> Result<&Endpoint, ApiError> {
        self.by_method.get(method).ok_or(ApiError::MethodNotFound)
    }

    pub fn resolve(&self, app: &App, method: &str) -> Option<Handler> {
        self.resolvers
            .iter()
            .find_map(|resolver| resolver(app, method))
    }
}
