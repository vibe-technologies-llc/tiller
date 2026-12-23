use std::{io, net::SocketAddr, sync::Arc, time::Duration};

use axum::body::{Body, to_bytes};
use hyper::{Request, StatusCode, client::conn::http1::handshake, header};
use hyper_util::rt::TokioIo;
use thiserror::Error;
use tokio::{join, net::TcpStream, time::timeout};
use tokio_rustls::{
    TlsConnector,
    rustls::{
        ClientConfig, Error as TlsError, RootCertStore,
        crypto::{CryptoProvider, ring},
        pki_types::{InvalidDnsNameError, ServerName},
    },
};

const HTTPS: u16 = 443;
const USER_AGENT: &str = concat!("tillerd/", env!("CARGO_PKG_VERSION"));

#[derive(Debug, Error)]
pub enum WayOutError {
    #[error("this server has no way to the internet")]
    Nowhere,
    #[error("\"{host}\" cannot be the name of a host")]
    UnfitName {
        host: String,
        #[source]
        source: InvalidDnsNameError,
    },
    #[error("encryption is not available")]
    EncryptionUnavailable(#[source] TlsError),
    #[error("could not be reached")]
    Unreachable(#[source] io::Error),
    #[error("no encrypted connection came about")]
    NotEncrypted(#[source] io::Error),
    #[error("the request could not be made")]
    UnfitRequest(#[source] hyper::http::Error),
    #[error("the connection broke")]
    Broken(#[source] hyper::Error),
    #[error("it answered {0}")]
    Refused(StatusCode),
    #[error("the answer could not be read or is larger than {largest} bytes")]
    UnreadableAnswer {
        largest: usize,
        #[source]
        source: axum::Error,
    },
    #[error("it did not answer within {seconds} s")]
    TookTooLong { seconds: u64 },
}

#[derive(Clone, Debug, Default)]
pub enum WayOut {
    #[default]
    Nowhere,
    Internet,
    Only {
        address: SocketAddr,
        authorities: Arc<RootCertStore>,
    },
}

impl WayOut {
    pub(crate) async fn fetch(
        &self,
        host: &str,
        path: &str,
        largest: usize,
        within: Duration,
    ) -> Result<Vec<u8>, WayOutError> {
        timeout(within, self.ask(host, path, largest))
            .await
            .unwrap_or(Err(WayOutError::TookTooLong {
                seconds: within.as_secs(),
            }))
    }

    async fn ask(&self, host: &str, path: &str, largest: usize) -> Result<Vec<u8>, WayOutError> {
        let name =
            ServerName::try_from(host.to_owned()).map_err(|source| WayOutError::UnfitName {
                host: host.to_owned(),
                source,
            })?;
        let request = Request::get(path)
            .header(header::HOST, host)
            .header(header::USER_AGENT, USER_AGENT)
            .header(header::ACCEPT, "application/json")
            .header(header::CONNECTION, "close")
            .body(Body::empty())
            .map_err(WayOutError::UnfitRequest)?;

        let (stream, connector) = self.connect(host).await?;

        let stream = connector
            .connect(name, stream)
            .await
            .map_err(WayOutError::NotEncrypted)?;

        let (mut sender, connection) = handshake(TokioIo::new(stream))
            .await
            .map_err(WayOutError::Broken)?;

        let exchange = async move {
            let answer = sender
                .send_request(request)
                .await
                .map_err(WayOutError::Broken)?;

            if answer.status() != StatusCode::OK {
                return Err(WayOutError::Refused(answer.status()));
            }

            to_bytes(Body::new(answer.into_body()), largest)
                .await
                .map(Vec::from)
                .map_err(|source| WayOutError::UnreadableAnswer { largest, source })
        };

        let (answer, _how_it_was_closed) = join!(exchange, connection);

        answer
    }

    async fn connect(&self, host: &str) -> Result<(TcpStream, TlsConnector), WayOutError> {
        let (stream, authorities) = match self {
            Self::Nowhere => return Err(WayOutError::Nowhere),

            Self::Internet => (
                TcpStream::connect((host, HTTPS)).await,
                Arc::new(webpki_roots::TLS_SERVER_ROOTS.iter().cloned().collect()),
            ),

            Self::Only {
                address,
                authorities,
            } => (TcpStream::connect(address).await, authorities.clone()),
        };

        Ok((
            stream.map_err(WayOutError::Unreachable)?,
            trusting(authorities)?,
        ))
    }
}

fn trusting(authorities: Arc<RootCertStore>) -> Result<TlsConnector, WayOutError> {
    let config = ClientConfig::builder_with_provider(provider())
        .with_safe_default_protocol_versions()
        .map_err(WayOutError::EncryptionUnavailable)?
        .with_root_certificates(authorities)
        .with_no_client_auth();

    Ok(TlsConnector::from(Arc::new(config)))
}

#[expect(deprecated)]
fn provider() -> Arc<CryptoProvider> {
    Arc::new(ring::default_provider())
}
