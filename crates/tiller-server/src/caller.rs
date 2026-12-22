use std::{net::SocketAddr, sync::Arc};

use axum::{
    extract::{ConnectInfo, FromRequestParts},
    http::request::Parts,
};

use crate::{
    ApiError, App, Context,
    access::{Moment, Purpose, Visitor},
    answered::answering,
};

pub struct Caller {
    app: App,
    visitor: Arc<Visitor>,
}

impl Caller {
    pub fn admitted(&self, method: &str) -> Result<App, ApiError> {
        self.app
            .access()
            .admit(&self.visitor, Purpose::Call(method))?;

        Ok(self.app.clone())
    }

    pub fn into_context(self) -> Context {
        let (_, answered) = answering();

        Context {
            app: self.app,
            visitor: self.visitor,
            connection: None,
            answered,
        }
    }
}

impl FromRequestParts<App> for Caller {
    type Rejection = <ConnectInfo<SocketAddr> as FromRequestParts<App>>::Rejection;

    async fn from_request_parts(parts: &mut Parts, app: &App) -> Result<Self, Self::Rejection> {
        let ConnectInfo(address) = ConnectInfo::from_request_parts(parts, app).await?;
        let query = parts.uri.query().unwrap_or_default();

        let visitor = app
            .access()
            .visitor(address, &parts.headers, query, Moment::now());

        Ok(Self {
            app: app.clone(),
            visitor: Arc::new(visitor),
        })
    }
}
