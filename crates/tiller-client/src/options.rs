use std::time::Duration;

use tiller_protocol::{
    Secret,
    calls::server::{ClientKind, Identify},
};

use crate::{Credential, Remembered};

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
    pub overview_only: bool,
    pub learns_the_ways: bool,
    pub reads_the_settings: bool,
    pub dashboard_as_seen: Option<String>,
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
            overview_only: false,
            learns_the_ways: false,
            reads_the_settings: false,
            dashboard_as_seen: None,
        }
    }

    pub(crate) fn identify(
        &self,
        access_token: Option<Secret>,
        api_key: Option<Secret>,
    ) -> Identify {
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
