use std::{num::NonZeroU16, time::Duration};

use base64::{Engine as _, prelude::BASE64_STANDARD};
use hyper::{
    HeaderMap, Method, Request, StatusCode,
    header::{ACCEPT, AUTHORIZATION, CONTENT_TYPE},
};
use serde_json::Value;
use tiller_config::{DeviceAddress, Login};

use super::DeviceTrouble;
use crate::{WayOut, way_out::Origin};

const LARGEST_ANSWER: usize = 64 * 1024;
const HTTP: u16 = 80;
const HTTPS: u16 = 443;
const JSON: &str = "application/json";

#[derive(Clone, Debug)]
pub struct Wire {
    pub way_out: WayOut,
    pub within: Duration,
}

pub struct Heard {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Vec<u8>,
}

#[derive(Default)]
pub struct Question<'a> {
    pub method: Method,
    pub path: &'a str,
    pub authorization: Option<String>,
    pub json: Option<Value>,
}

impl<'a> Question<'a> {
    pub fn get(path: &'a str) -> Self {
        Self {
            path,
            ..Self::default()
        }
    }
}

impl Wire {
    pub async fn put(&self, to: &Origin, question: Question<'_>) -> Result<Heard, DeviceTrouble> {
        let Question {
            method,
            path,
            authorization,
            json,
        } = question;

        let mut request = Request::builder().method(method).uri(path);

        if let Some(authorization) = authorization {
            request = request.header(AUTHORIZATION, authorization);
        }

        if json.is_some() {
            request = request.header(CONTENT_TYPE, JSON);
        }

        let answered = self
            .way_out
            .send(
                to,
                request.header(ACCEPT, "*/*"),
                json.map_or_else(Vec::new, |json| json.to_string().into_bytes()),
                LARGEST_ANSWER,
                self.within,
            )
            .await?;

        Ok(Heard {
            status: answered.status,
            headers: answered.headers,
            body: answered.body?,
        })
    }
}

impl Heard {
    pub fn agreed(self) -> Result<Self, DeviceTrouble> {
        match self.status {
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Err(DeviceTrouble::LoginRefused),
            status if status.is_success() => Ok(self),
            status => Err(DeviceTrouble::Answered(status)),
        }
    }

    pub fn json(self) -> Result<Value, DeviceTrouble> {
        serde_json::from_slice(&self.agreed()?.body).map_err(|_| DeviceTrouble::Unreadable)
    }
}

pub fn origin_of(address: &DeviceAddress, is_encrypted: bool) -> Origin {
    let usual = if is_encrypted { HTTPS } else { HTTP };

    Origin {
        is_encrypted,
        host: address.host.clone(),
        port: address.port.map_or(usual, NonZeroU16::get),
    }
}

pub fn basic(login: &Login) -> String {
    let told = format!("{}:{}", login.user, login.password.reveal());

    format!("Basic {}", BASE64_STANDARD.encode(told))
}
