use std::{fmt, time::Duration};

use tiller_protocol::{
    Secret,
    calls::server::{ClientKind, Identify},
};

use crate::Remembered;

const TWENTY_MINUTES: Duration = Duration::from_mins(20);
const CONSOLE_ENTRIES: usize = 1000;

#[derive(Clone, Debug)]
pub struct SessionOptions {
    pub client_name: String,
    pub version: String,
    pub kind: ClientKind,
    pub url: String,
    pub credential: Option<Credential>,
    pub history: Duration,
    pub console_entries: usize,
    pub remembered: Option<Remembered>,
}

#[derive(Clone, PartialEq, Eq)]
pub enum Credential {
    AccessToken(String),
    ApiKey(String),
}

impl fmt::Debug for Credential {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::AccessToken(_) => "AccessToken(..)",
            Self::ApiKey(_) => "ApiKey(..)",
        })
    }
}

impl SessionOptions {
    pub fn new(client_name: &str, version: &str, kind: ClientKind) -> Self {
        Self {
            client_name: client_name.to_owned(),
            version: version.to_owned(),
            kind,
            url: String::new(),
            credential: None,
            history: TWENTY_MINUTES,
            console_entries: CONSOLE_ENTRIES,
            remembered: None,
        }
    }

    pub(crate) fn identify(&self) -> Identify {
        let (access_token, api_key) = match self.credential.clone() {
            Some(Credential::AccessToken(token)) => (Some(Secret::new(token)), None),
            Some(Credential::ApiKey(key)) => (None, Some(Secret::new(key))),
            None => (None, None),
        };

        Identify {
            client_name: self.client_name.clone(),
            version: self.version.clone(),
            kind: self.kind,
            url: self.url.clone(),
            access_token,
            api_key,
        }
    }
}
