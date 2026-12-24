use std::time::Duration;

use hyper::{Request, StatusCode};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Map, Value};
use tiller_config::DeviceUrl;
use tiller_protocol::{
    Secret,
    calls::{
        access::Users,
        history::{AllTotals, JobTotals},
    },
};

use super::ImportError;
use crate::{
    WayOut, WayOutError,
    way_out::{Answered, Origin},
};

const MOONRAKERS_PORT: u16 = 7125;
const KEY: &str = "x-api-key";
const LONGEST_WORDS: usize = 300;

#[derive(Clone, Copy, Debug)]
pub struct Bounds {
    pub answer_bytes: usize,
    pub all_bytes: usize,
    pub within: Duration,
    pub jobs: usize,
    pub jobs_at_once: usize,
    pub namespaces: usize,
}

impl Default for Bounds {
    fn default() -> Self {
        Self {
            answer_bytes: 32 * 1024 * 1024,
            all_bytes: 256 * 1024 * 1024,
            within: Duration::from_secs(30),
            jobs: 100_000,
            jobs_at_once: 100,
            namespaces: 256,
        }
    }
}

pub struct Moonraker<'a> {
    way_out: &'a WayOut,
    origin: Origin,
    prefix: String,
    key: Option<Secret>,
    bounds: Bounds,
    bytes_read: usize,
}

#[derive(Deserialize)]
struct Enveloped<T> {
    result: T,
}

#[derive(Deserialize)]
struct Failed {
    error: Failure,
}

#[derive(Deserialize)]
struct Failure {
    message: String,
}

#[derive(Deserialize)]
pub struct About {
    pub moonraker_version: String,
    #[serde(default)]
    pub components: Vec<String>,
}

#[derive(Deserialize)]
struct Page {
    jobs: Vec<Value>,
}

#[derive(Deserialize)]
struct Namespaces {
    namespaces: Vec<String>,
}

#[derive(Deserialize)]
struct Item {
    value: Map<String, Value>,
}

#[derive(Deserialize)]
struct Webcams {
    webcams: Vec<Value>,
}

impl<'a> Moonraker<'a> {
    pub fn at(
        address: &str,
        key: Option<Secret>,
        way_out: &'a WayOut,
        bounds: Bounds,
    ) -> Result<Self, ImportError> {
        let address = address.trim();
        let is_bare = !address.contains("://");

        let whole = if is_bare {
            format!("http://{address}")
        } else {
            address.to_owned()
        };

        let url = DeviceUrl::try_from(whole).map_err(ImportError::UnfitAddress)?;
        let names_a_port = address
            .rsplit_once(']')
            .map_or(address, |(_, rest)| rest)
            .contains(':');

        let mut origin = Origin::from(&url);

        if is_bare && !names_a_port {
            origin.port = MOONRAKERS_PORT;
        }

        let prefix = url
            .path_and_query()
            .split('?')
            .next()
            .unwrap_or_default()
            .trim_end_matches('/')
            .to_owned();

        Ok(Self {
            way_out,
            origin,
            prefix,
            key,
            bounds,
            bytes_read: 0,
        })
    }

    pub fn name(&self) -> String {
        format!("{}{}", self.origin, self.prefix)
    }

    pub async fn about(&mut self) -> Result<About, ImportError> {
        self.read("/server/info").await
    }

    pub async fn jobs(&mut self) -> Result<Vec<Value>, ImportError> {
        let limit = self.bounds.jobs;
        let mut jobs = Vec::new();

        loop {
            let path = format!(
                "/server/history/list?limit={}&start={}&order=asc",
                self.bounds.jobs_at_once,
                jobs.len()
            );
            let page = self.read::<Page>(&path).await?;

            if page.jobs.is_empty() {
                return Ok(jobs);
            }

            jobs.extend(page.jobs);

            if jobs.len() > limit {
                return Err(self.too_many("prints", limit));
            }
        }
    }

    pub async fn totals(&mut self) -> Result<JobTotals, ImportError> {
        self.read::<AllTotals>("/server/history/totals")
            .await
            .map(|all| all.job_totals)
    }

    pub async fn namespaces(&mut self) -> Result<Vec<String>, ImportError> {
        let limit = self.bounds.namespaces;
        let Namespaces { namespaces } = self.read("/server/database/list").await?;

        if namespaces.len() > limit {
            return Err(self.too_many("namespaces", limit));
        }

        Ok(namespaces)
    }

    pub async fn items(&mut self, namespace: &str) -> Result<Map<String, Value>, ImportError> {
        let namespace = utf8_percent_encode(namespace, NON_ALPHANUMERIC);
        let path = format!("/server/database/item?namespace={namespace}");

        self.read::<Item>(&path).await.map(|item| item.value)
    }

    pub async fn webcams(&mut self) -> Result<Vec<Value>, ImportError> {
        self.read::<Webcams>("/server/webcams/list")
            .await
            .map(|all| all.webcams)
    }

    pub async fn users(&mut self) -> Result<Vec<String>, ImportError> {
        self.read::<Users>("/access/users/list").await.map(|all| {
            all.users
                .into_iter()
                .map(|user| in_short(&user.username))
                .collect()
        })
    }

    fn too_many(&self, what: &'static str, limit: usize) -> ImportError {
        ImportError::TooMany {
            moonraker: self.name(),
            what,
            limit,
        }
    }

    async fn read<T: DeserializeOwned>(&mut self, path: &str) -> Result<T, ImportError> {
        let bytes = self.get(path).await?;

        self.bytes_read += bytes.len();

        if self.bytes_read > self.bounds.all_bytes {
            return Err(ImportError::TooMuch {
                moonraker: self.name(),
                limit: self.bounds.all_bytes,
            });
        }

        serde_json::from_slice::<Enveloped<T>>(&bytes)
            .map(|answer| answer.result)
            .map_err(|source| ImportError::NotAMoonraker {
                moonraker: self.name(),
                path: path.to_owned(),
                source,
            })
    }

    async fn get(&self, path: &str) -> Result<Vec<u8>, ImportError> {
        let unanswered = |source: WayOutError| ImportError::NoAnswer {
            moonraker: self.name(),
            path: path.to_owned(),
            source,
        };

        let mut request = Request::get(format!("{}{path}", self.prefix))
            .header(hyper::header::ACCEPT, "application/json");

        if let Some(key) = &self.key {
            request = request.header(KEY, key.reveal());
        }

        let Answered { status, body, .. } = self
            .way_out
            .send(
                &self.origin,
                request,
                Vec::new(),
                self.bounds.answer_bytes,
                self.bounds.within,
            )
            .await
            .map_err(unanswered)?;

        if status == StatusCode::OK {
            return body.map_err(unanswered);
        }

        if status == StatusCode::UNAUTHORIZED {
            return Err(ImportError::SignInNeeded {
                moonraker: self.name(),
                hint: match self.key {
                    Some(_) => "The one that was given is not its key",
                    None => "Mainsail shows it under Settings, General",
                },
            });
        }

        let words = body
            .ok()
            .and_then(|body| serde_json::from_slice::<Failed>(&body).ok())
            .map_or_else(
                || "nothing more was said".to_owned(),
                |failed| in_short(&failed.error.message),
            );

        Err(ImportError::Refused {
            moonraker: self.name(),
            path: path.to_owned(),
            status: status.as_u16(),
            words,
        })
    }
}

pub fn in_short(words: &str) -> String {
    words
        .chars()
        .filter(|sign| !sign.is_control())
        .take(LONGEST_WORDS)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bare_name_means_moonrakers_port_and_a_whole_address_what_it_says() {
        let named = |address: &str| {
            Moonraker::at(address, None, &WayOut::Nowhere, Bounds::default())
                .map(|moonraker| moonraker.name())
                .ok()
        };

        for (address, name) in [
            ("printer.local", "http://printer.local:7125"),
            ("192.168.1.20:7126", "http://192.168.1.20:7126"),
            ("http://printer.local", "http://printer.local"),
            ("http://printer.local/one/", "http://printer.local/one"),
            ("[fd00::7]", "http://[fd00::7]:7125"),
            ("https://printer.example.com", "https://printer.example.com"),
        ] {
            assert_eq!(named(address).as_deref(), Some(name), "{address}");
        }

        for address in ["", "ftp://a", "http://ada:hunter2@printer.local", "a b"] {
            assert_eq!(named(address), None, "{address}");
        }
    }
}
