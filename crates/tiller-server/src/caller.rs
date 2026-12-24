use std::{net::SocketAddr, sync::Arc};

use axum::{
    extract::{ConnectInfo, FromRequestParts},
    http::{Uri, request::Parts},
};
use tiller_protocol::Secret;

use crate::{
    ApiError, App, Context,
    access::{CameraPass, CameraSeen, Moment, Purpose, Visitor},
    answered::answering,
    cameras::{
        address::{hls_parts, signed_part_and_token},
        playlist::{Resource, with_reload},
        streamers::AtStreamer,
    },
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
        uid: &str,
        token: Option<&Secret>,
    ) -> Result<(App, Option<CameraPass>), ApiError> {
        self.admitted(method)
            .map(|app| (app, None))
            .or_else(|refused| {
                let pass = token
                    .and_then(|token| self.pass_with(token, CameraSeen::Ours(uid)))
                    .ok_or(refused)?;

                Ok((self.app.clone(), Some(pass)))
            })
    }

    pub fn admitted_to_streamer(
        &self,
        method: &str,
        asked: &Uri,
    ) -> Result<(App, AtStreamer, Option<CameraPass>), ApiError> {
        let paths = &self.app.config().cameras.paths;
        let place = |query| AtStreamer::of(paths, asked.path(), query);

        let refused = match self.admitted(method) {
            Ok(app) => {
                let streamer = place(asked.query()).ok_or(ApiError::PathNotFound)?;

                return Ok((app, streamer, None));
            }

            Err(refused) => refused,
        };

        let query = asked.query().unwrap_or_default();

        if let Some((signed, token, behind)) = hls_parts(query) {
            let admitted = Resource::of(&token).and_then(|resource| {
                let streamer = place(Some(signed))?;
                let camera = CameraSeen::Hls(resource, asked.path(), &streamer);
                let pass = self.pass_with(&token, camera)?;
                let target = with_reload(streamer, behind, resource)?;

                Some((self.app.clone(), target, Some(pass)))
            });

            return admitted.ok_or(refused);
        }

        let shown = signed_part_and_token(query);
        let admitted = shown.and_then(|(signed, token)| {
            let streamer = place(Some(signed))?;
            let pass = self.pass_with(&token, CameraSeen::AtAStreamer(&streamer))?;

            Some((self.app.clone(), streamer, Some(pass)))
        });

        admitted.ok_or(refused)
    }

    fn pass_with(&self, token: &Secret, camera: CameraSeen<'_>) -> Option<CameraPass> {
        self.app.access().camera_pass(token, camera, Moment::now())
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
