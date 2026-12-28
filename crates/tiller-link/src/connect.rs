use std::{io, net::SocketAddr, time::Duration};

use tiller_client::words_of_a_refusal;
use tiller_protocol::Secret;
use tokio::{
    io::{AsyncRead, AsyncWrite},
    net::{TcpStream, lookup_host},
    time::timeout,
};
use tokio_tungstenite::{
    WebSocketStream, client_async_with_config,
    tungstenite::{
        Error as SocketError,
        client::IntoClientRequest as _,
        http::{
            HeaderMap, HeaderValue, Response,
            header::{AUTHORIZATION, LOCATION, USER_AGENT as USER_AGENT_HEADER},
        },
        protocol::WebSocketConfig,
    },
};

use crate::{
    Address, LinkError,
    broadcast::Followed,
    fetch::{USER_AGENT, is_fit_for_a_request, nothing_there},
    trust::Trust,
};

pub const SIGN_OF_CLOUDFLARE: &str = "cf-ray";
const LARGEST_MESSAGE: usize = 64 * 1024 * 1024;

pub trait Wire: AsyncRead + AsyncWrite + Send + Unpin {}

impl<T: AsyncRead + AsyncWrite + Send + Unpin> Wire for T {}

pub type Socket = WebSocketStream<Box<dyn Wire>>;

pub async fn connect(
    address: &Address,
    trust: &Trust,
    limit: Duration,
) -> Result<Socket, LinkError> {
    timeout(
        limit,
        open(
            address,
            &address.websocket(),
            trust,
            limit,
            None,
            LARGEST_MESSAGE,
        ),
    )
    .await
    .unwrap_or_else(|_| Err(LinkError::TimedOut(address.clone())))?
    .map_err(|error| turned_away(address, error))
}

pub async fn connect_through_cloudflare(
    address: &Address,
    trust: &Trust,
    limit: Duration,
    pass: Option<&Secret>,
) -> Result<Socket, LinkError> {
    timeout(
        limit,
        open(
            address,
            &address.websocket(),
            trust,
            limit,
            Some(headers(pass)),
            LARGEST_MESSAGE,
        ),
    )
    .await
    .unwrap_or_else(|_| Err(LinkError::TimedOut(address.clone())))
    .map_err(without_internet)?
    .map_err(|error| turned_away(address, error))
}

pub async fn connect_to_a_camera(followed: &Followed, trust: &Trust) -> Result<Socket, LinkError> {
    let Followed {
        address,
        path,
        pass,
        largest,
        first_within,
        ..
    } = followed;

    if !is_fit_for_a_request(path) {
        return Err(nothing_there(address, path));
    }

    let opened = open(
        address,
        &address.socket_at(path),
        trust,
        *first_within,
        Some(headers(pass.as_ref())),
        *largest,
    )
    .await?;

    opened.map_err(|error| match error {
        SocketError::Http(response) if matches!(response.status().as_u16(), 404 | 410) => {
            nothing_there(address, path)
        }

        error => turned_away(address, error),
    })
}

pub fn pass_header(pass: &Secret) -> (&'static str, String) {
    ("Authorization", format!("Bearer {}", pass.reveal()))
}

fn headers(pass: Option<&Secret>) -> HeaderMap {
    let mut headers =
        HeaderMap::from_iter([(USER_AGENT_HEADER, HeaderValue::from_static(USER_AGENT))]);

    if let Some((_, value)) = pass.map(pass_header)
        && let Ok(mut shown) = HeaderValue::from_str(&value)
    {
        shown.set_sensitive(true);
        headers.insert(AUTHORIZATION, shown);
    }

    headers
}

async fn open(
    address: &Address,
    url: &str,
    trust: &Trust,
    limit: Duration,
    headers: Option<HeaderMap>,
    largest: usize,
) -> Result<Result<Socket, SocketError>, LinkError> {
    let wire = wire(address, trust, limit).await?;
    let mut request = match url.into_client_request() {
        Ok(request) => request,
        Err(error) => return Ok(Err(error)),
    };

    request.headers_mut().extend(headers.unwrap_or_default());

    let config = WebSocketConfig::default()
        .max_message_size(Some(largest))
        .max_frame_size(Some(largest));

    Ok(client_async_with_config(request, wire, Some(config))
        .await
        .map(|(socket, _)| socket))
}

pub async fn wire(
    address: &Address,
    trust: &Trust,
    limit: Duration,
) -> Result<Box<dyn Wire>, LinkError> {
    let stream = reach(address, limit).await?;

    Ok(if address.is_secure() {
        Box::new(trust.encrypt(address, stream).await?)
    } else {
        Box::new(stream)
    })
}

async fn reach(address: &Address, limit: Duration) -> Result<TcpStream, LinkError> {
    let not_found = |source| LinkError::NameNotFound {
        host: address.host().to_owned(),
        source,
    };

    let places: Vec<SocketAddr> = lookup_host((address.host(), address.port()))
        .await
        .map_err(not_found)?
        .collect();
    let share = limit / u32::try_from(places.len()).unwrap_or(u32::MAX).max(1);
    let mut problem = not_found(io::ErrorKind::NotFound.into());

    for place in places {
        problem = match timeout(share, reach_one(place)).await {
            Ok(Ok(stream)) => return Ok(stream),

            Ok(Err(error)) if error.kind() == io::ErrorKind::ConnectionRefused => {
                LinkError::Refused(address.clone())
            }

            Ok(Err(source)) => LinkError::Unreachable {
                address: address.clone(),
                source,
            },

            Err(_) => LinkError::TimedOut(address.clone()),
        };
    }

    Err(problem)
}

async fn reach_one(place: SocketAddr) -> io::Result<TcpStream> {
    let stream = TcpStream::connect(place).await?;

    stream.set_nodelay(true)?;
    forget_unsent_bytes_when_dropped(&stream)?;

    Ok(stream)
}

fn forget_unsent_bytes_when_dropped(stream: &TcpStream) -> io::Result<()> {
    stream.set_zero_linger()
}

fn turned_away(address: &Address, error: SocketError) -> LinkError {
    let address = address.clone();

    match error {
        SocketError::Http(response) => answered(address, &response),

        SocketError::Io(source) if source.kind() != io::ErrorKind::UnexpectedEof => {
            LinkError::Unreachable { address, source }
        }

        _ => LinkError::NotAPrintersServer(address),
    }
}

fn answered(address: Address, response: &Response<Option<Vec<u8>>>) -> LinkError {
    let header = |name: &str| {
        response
            .headers()
            .get(name)
            .and_then(|value| value.to_str().ok())
    };

    refusal(
        address,
        &Refusal {
            status: response.status().as_u16(),
            location: header(LOCATION.as_str()),
            is_from_cloudflare: header(SIGN_OF_CLOUDFLARE).is_some(),
            body: response.body().as_deref().unwrap_or_default(),
        },
    )
}

pub struct Refusal<'a> {
    pub status: u16,
    pub location: Option<&'a str>,
    pub is_from_cloudflare: bool,
    pub body: &'a [u8],
}

pub fn refusal(address: Address, refused: &Refusal<'_>) -> LinkError {
    if refused.is_from_cloudflare {
        return refusal_through_cloudflare(address, refused);
    }

    match (refused.status, refused.location) {
        (401 | 403, _) => LinkError::Unauthorised(address),
        (502 | 504, _) => LinkError::NothingBehindProxy(address),

        (300..=399, Some(location)) => LinkError::Redirected {
            address,
            location: location.to_owned(),
        },

        (status @ (400 | 429 | 500..=599), _) => LinkError::TurnedDown { address, status },

        _ => LinkError::NotAPrintersServer(address),
    }
}

fn refusal_through_cloudflare(address: Address, refused: &Refusal<'_>) -> LinkError {
    let from_the_printer = words_of_a_refusal(refused.body);

    match (refused.status, from_the_printer) {
        (403 | 503, Some(words)) => LinkError::DoorClosed { address, words },

        (401 | 300..=399, _) => LinkError::AsksToSignIn(address),
        (403, None) => LinkError::NotOnTheList(address),
        (502 | 504, _) => LinkError::NothingBehindProxy(address),
        (530, _) => LinkError::TunnelDown(address),
        (status @ (400 | 429 | 500..=599), _) => LinkError::TurnedDown { address, status },
        _ => LinkError::NotAPrintersServer(address),
    }
}

pub fn without_internet(problem: LinkError) -> LinkError {
    match problem {
        LinkError::NameNotFound { host, .. } => LinkError::NoInternet { host },
        problem => problem,
    }
}

#[cfg(test)]
mod tests;
