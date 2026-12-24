use std::{
    convert::Infallible,
    fmt::{self, Display, Formatter},
    future::pending,
    io,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    pin::Pin,
    sync::Arc,
    time::Duration,
};

use axum::body::{Body, to_bytes};
use hyper::{
    HeaderMap, Request, Response, StatusCode, body::Incoming, client::conn::http1::Builder, header,
    http::request,
};
use hyper_util::rt::TokioIo;
use thiserror::Error;
use tiller_config::DeviceUrl;
use tokio::{
    io::{AsyncRead, AsyncWrite},
    net::{TcpStream, UdpSocket, lookup_host},
    time::{Instant, timeout, timeout_at},
};
use tokio_rustls::{
    TlsConnector,
    client::TlsStream,
    rustls::{
        ClientConfig, Error as TlsError, RootCertStore,
        crypto::{CryptoProvider, ring},
        pki_types::{InvalidDnsNameError, ServerName},
    },
};

const HTTP: u16 = 80;
const HTTPS: u16 = 443;
const LONGEST_HEAD: usize = 64 * 1024;
const FAR_AWAY: (Ipv4Addr, u16) = (Ipv4Addr::new(192, 0, 2, 1), 9);
pub(crate) const OUR_NAME: &str = concat!("tillerd/", env!("CARGO_PKG_VERSION"));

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
    #[error("it took the request and did not answer within {seconds} s")]
    NoAnswer { seconds: u64 },
    #[error("an address without encryption is only used on the home network")]
    OutsideHome,
}

impl WayOutError {
    pub(crate) fn may_have_arrived(&self) -> bool {
        matches!(self, Self::Broken(_) | Self::NoAnswer { .. })
    }

    pub(crate) fn may_pass(&self) -> bool {
        !matches!(
            self,
            Self::Nowhere
                | Self::UnfitName { .. }
                | Self::EncryptionUnavailable(_)
                | Self::UnfitRequest(_)
                | Self::OutsideHome
        )
    }
}

pub(crate) trait Wire: AsyncRead + AsyncWrite + Send + Sync + Unpin {}

impl<T: AsyncRead + AsyncWrite + Send + Sync + Unpin> Wire for T {}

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Origin {
    pub is_encrypted: bool,
    pub host: String,
    pub port: u16,
}

impl Origin {
    pub fn encrypted(host: &str) -> Self {
        Self {
            is_encrypted: true,
            host: host.to_owned(),
            port: HTTPS,
        }
    }

    pub(crate) fn authority(&self) -> String {
        let host = if self.host.contains(':') {
            format!("[{}]", self.host)
        } else {
            self.host.clone()
        };
        let usual = if self.is_encrypted { HTTPS } else { HTTP };

        if self.port == usual {
            host
        } else {
            format!("{host}:{}", self.port)
        }
    }
}

impl From<&DeviceUrl> for Origin {
    fn from(url: &DeviceUrl) -> Self {
        Self {
            is_encrypted: url.is_encrypted,
            host: url.host.clone(),
            port: url.port,
        }
    }
}

impl Display for Origin {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let scheme = if self.is_encrypted { "https" } else { "http" };

        write!(formatter, "{scheme}://{}", self.authority())
    }
}

pub struct Answered {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Result<Vec<u8>, WayOutError>,
}

impl WayOut {
    pub(crate) async fn fetch(
        &self,
        host: &str,
        path: &str,
        largest: usize,
        within: Duration,
    ) -> Result<Vec<u8>, WayOutError> {
        let request = Request::get(path).header(header::ACCEPT, "application/json");

        let answered = self
            .send(
                &Origin::encrypted(host),
                request,
                Vec::new(),
                largest,
                within,
            )
            .await?;

        if answered.status == StatusCode::OK {
            answered.body
        } else {
            Err(WayOutError::Refused(answered.status))
        }
    }

    pub(crate) async fn send(
        &self,
        to: &Origin,
        request: request::Builder,
        body: Vec<u8>,
        largest: usize,
        within: Duration,
    ) -> Result<Answered, WayOutError> {
        let seconds = within.as_secs();
        let request = request
            .header(header::HOST, to.authority())
            .header(header::USER_AGENT, OUR_NAME)
            .header(header::CONNECTION, "close")
            .body(Body::from(body))
            .map_err(WayOutError::UnfitRequest)?;

        let deadline = Instant::now() + within;
        let too_long = |_| WayOutError::TookTooLong { seconds };

        let wire = timeout_at(deadline, self.connect(to))
            .await
            .map_err(too_long)??;

        exchange(wire, request, largest, deadline, seconds).await
    }

    pub(crate) async fn connect(&self, to: &Origin) -> Result<Box<dyn Wire>, WayOutError> {
        self.connect_trusting(to, None).await
    }

    pub(crate) async fn connect_trusting(
        &self,
        to: &Origin,
        only: Option<Arc<RootCertStore>>,
    ) -> Result<Box<dyn Wire>, WayOutError> {
        Ok(if to.is_encrypted {
            Box::new(self.connect_encrypted(to, only).await?)
        } else {
            Box::new(self.connect_at_home(to).await?)
        })
    }

    pub(crate) async fn is_outside(&self, to: &Origin, within: Duration) -> bool {
        let looked_up = timeout(within, self.at_home(to)).await;

        !to.is_encrypted && matches!(looked_up, Ok(Err(WayOutError::OutsideHome)))
    }

    pub(crate) async fn address_at_home(&self) -> Option<IpAddr> {
        if !matches!(self, Self::Internet) {
            return None;
        }

        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).await.ok()?;

        socket.connect(FAR_AWAY).await.ok()?;

        let address = socket.local_addr().ok()?.ip();

        (is_at_home(address) && !address.is_loopback()).then_some(address)
    }

    async fn connect_encrypted(
        &self,
        to: &Origin,
        only: Option<Arc<RootCertStore>>,
    ) -> Result<TlsStream<TcpStream>, WayOutError> {
        let name =
            ServerName::try_from(to.host.clone()).map_err(|source| WayOutError::UnfitName {
                host: to.host.clone(),
                source,
            })?;

        let (stream, authorities) = match self {
            Self::Nowhere => return Err(WayOutError::Nowhere),

            Self::Internet => (
                TcpStream::connect((to.host.as_str(), to.port)).await,
                Arc::new(webpki_roots::TLS_SERVER_ROOTS.iter().cloned().collect()),
            ),

            Self::Only {
                address,
                authorities,
            } => (TcpStream::connect(address).await, authorities.clone()),
        };

        trusting(only.unwrap_or(authorities))?
            .connect(name, stream.map_err(WayOutError::Unreachable)?)
            .await
            .map_err(WayOutError::NotEncrypted)
    }

    async fn connect_at_home(&self, to: &Origin) -> Result<TcpStream, WayOutError> {
        let addresses = self.at_home(to).await?;

        TcpStream::connect(addresses.as_slice())
            .await
            .map_err(WayOutError::Unreachable)
    }

    async fn at_home(&self, to: &Origin) -> Result<Vec<SocketAddr>, WayOutError> {
        let is_within_reach: fn(IpAddr) -> bool = match self {
            Self::Nowhere => return Err(WayOutError::Nowhere),
            Self::Internet => is_at_home,
            Self::Only { .. } => |address| address.is_loopback(),
        };

        let addresses = lookup_host((to.host.as_str(), to.port))
            .await
            .map_err(WayOutError::Unreachable)?
            .filter(|address| is_within_reach(address.ip()))
            .collect::<Vec<_>>();

        if addresses.is_empty() {
            Err(WayOutError::OutsideHome)
        } else {
            Ok(addresses)
        }
    }
}

pub(crate) fn is_at_home(address: IpAddr) -> bool {
    match address.to_canonical() {
        IpAddr::V4(address) => {
            let [first, second, ..] = address.octets();

            let is_shared_by_a_provider_or_a_private_net =
                first == 100 && (64..128).contains(&second);

            address.is_private()
                || address.is_loopback()
                || address.is_link_local()
                || is_shared_by_a_provider_or_a_private_net
        }

        IpAddr::V6(address) => {
            address.is_loopback() || address.is_unique_local() || address.is_unicast_link_local()
        }
    }
}

pub(crate) struct Opened {
    pub answer: Response<Incoming>,
    pub connection: Pin<Box<dyn Future<Output = Infallible> + Send>>,
}

pub(crate) async fn open<S>(stream: S, request: Request<Body>) -> Result<Opened, hyper::Error>
where
    S: AsyncRead + AsyncWrite + Send + Unpin + 'static,
{
    let (mut sender, connection) = Builder::new()
        .max_buf_size(LONGEST_HEAD)
        .handshake(TokioIo::new(stream))
        .await?;

    let mut connection: Pin<Box<dyn Future<Output = Infallible> + Send>> = Box::pin(async {
        let _how_it_was_closed = connection.await;

        pending().await
    });

    let answer = tokio::select! {
        answer = sender.send_request(request) => answer?,
        never = &mut connection => match never {},
    };

    Ok(Opened { answer, connection })
}

async fn exchange(
    wire: Box<dyn Wire>,
    request: Request<Body>,
    largest: usize,
    deadline: Instant,
    seconds: u64,
) -> Result<Answered, WayOutError> {
    let unanswered = |_| WayOutError::NoAnswer { seconds };

    let Opened { answer, connection } = timeout_at(deadline, open(wire, request))
        .await
        .map_err(unanswered)?
        .map_err(WayOutError::Broken)?;
    let status = answer.status();
    let headers = answer.headers().clone();

    let reading = timeout_at(deadline, to_bytes(Body::new(answer.into_body()), largest));

    let read = tokio::select! {
        read = reading => read,
        never = connection => match never {},
    };

    let body = read.map_err(unanswered).and_then(|read| {
        read.map(Vec::from)
            .map_err(|source| WayOutError::UnreadableAnswer { largest, source })
    });

    Ok(Answered {
        status,
        headers,
        body,
    })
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_is_every_net_that_strangers_cannot_reach() {
        for address in [
            "127.0.0.1",
            "192.168.1.7",
            "10.0.0.2",
            "172.20.0.1",
            "169.254.3.4",
            "100.101.102.103",
            "::1",
            "fd00::7",
            "fe80::1",
            "::ffff:192.168.1.7",
        ] {
            assert!(is_at_home(address.parse().unwrap()), "{address}");
        }

        for address in [
            "159.203.148.75",
            "100.128.0.1",
            "172.32.0.1",
            "2606:4700::1111",
            "::ffff:1.1.1.1",
        ] {
            assert!(!is_at_home(address.parse().unwrap()), "{address}");
        }
    }

    #[tokio::test]
    async fn without_encryption_nothing_leaves_the_home() {
        let outside = Origin {
            is_encrypted: false,
            host: "192.0.2.1".to_owned(),
            port: 80,
        };

        let refused = WayOut::Internet
            .send(
                &outside,
                Request::post("/"),
                Vec::new(),
                1024,
                Duration::from_secs(5),
            )
            .await;

        assert!(matches!(refused, Err(WayOutError::OutsideHome)));
        assert!(
            WayOut::Internet
                .is_outside(&outside, Duration::from_secs(5))
                .await
        );
    }

    #[test]
    fn an_origin_names_its_port_only_where_it_is_unusual() {
        let origin = |is_encrypted, host: &str, port| {
            Origin {
                is_encrypted,
                host: host.to_owned(),
                port,
            }
            .to_string()
        };

        assert_eq!(origin(true, "ntfy.sh", 443), "https://ntfy.sh");
        assert_eq!(origin(false, "fd00::7", 80), "http://[fd00::7]");
        assert_eq!(origin(false, "ntfy.lan", 8080), "http://ntfy.lan:8080");
    }
}
