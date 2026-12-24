use std::{net::SocketAddr, sync::Arc};

use axum::{
    extract::{ConnectInfo, FromRequestParts},
    http::request::Parts,
};
use tiller_protocol::Secret;

use crate::{
    ApiError, App, Context,
    access::{CameraPass, Moment, Purpose, Visitor},
    answered::answering,
    cloudflare::Voucher,
};

pub struct Caller {
    app: App,
    visitor: Arc<Visitor>,
}

impl FromRequestParts<App> for Visitor {
    type Rejection = <ConnectInfo<SocketAddr> as FromRequestParts<App>>::Rejection;

    async fn from_request_parts(parts: &mut Parts, app: &App) -> Result<Self, Self::Rejection> {
        let ConnectInfo(address) = ConnectInfo::from_request_parts(parts, app).await?;
        let query = parts.uri.query().unwrap_or_default();
        let voucher = parts.extensions.get::<Voucher>().cloned();

        Ok(app
            .access()
            .visitor(address, &parts.headers, query, voucher, Moment::now()))
    }
}

impl Caller {
    pub fn admitted(&self, method: &str) -> Result<App, ApiError> {
        self.app
            .access()
            .admit(&self.visitor, Purpose::Call(method))?;

        Ok(self.app.clone())
    }

    pub fn admitted_to_camera(
        &self,
        method: &str,
        camera: &str,
        token: Option<&Secret>,
    ) -> Result<(App, Option<CameraPass>), ApiError> {
        self.admitted(method)
            .map(|app| (app, None))
            .or_else(|refused| {
                let pass = token
                    .and_then(|token| self.app.access().camera_pass(token, camera, Moment::now()))
                    .ok_or(refused)?;

                Ok((self.app.clone(), Some(pass)))
            })
    }

    pub fn visitor(&self) -> Arc<Visitor> {
        Arc::clone(&self.visitor)
    }

    pub fn into_context(self) -> Context {
        let (_, answered) = answering();

        Context {
            app: self.app,
            visitor: self.visitor,
            connection: None,
            answered,
            places: None,
        }
    }
}

impl FromRequestParts<App> for Caller {
    type Rejection = <Visitor as FromRequestParts<App>>::Rejection;

    async fn from_request_parts(parts: &mut Parts, app: &App) -> Result<Self, Self::Rejection> {
        let visitor = Visitor::from_request_parts(parts, app).await?;

        Ok(Self {
            app: app.clone(),
            visitor: Arc::new(visitor),
        })
    }
}
