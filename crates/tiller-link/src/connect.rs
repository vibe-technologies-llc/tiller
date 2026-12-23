use std::{io, net::SocketAddr, time::Duration};

use tokio::{
    io::{AsyncRead, AsyncWrite},
    net::{TcpStream, lookup_host},
    time::timeout,
};
use tokio_tungstenite::{
    WebSocketStream, client_async_with_config,
    tungstenite::{
        Error as SocketError,
        http::{Response, header::LOCATION},
        protocol::WebSocketConfig,
    },
};

use crate::{Address, LinkError, trust::Trust};

const LARGEST_MESSAGE: usize = 64 * 1024 * 1024;

pub trait Wire: AsyncRead + AsyncWrite + Send + Unpin {}

impl<T: AsyncRead + AsyncWrite + Send + Unpin> Wire for T {}

pub type Socket = WebSocketStream<Box<dyn Wire>>;

pub async fn connect(
    address: &Address,
    trust: &Trust,
    limit: Duration,
) -> Result<Socket, LinkError> {
    timeout(limit, open(address, trust, limit))
        .await
        .unwrap_or_else(|_| Err(LinkError::TimedOut(address.clone())))
}

async fn open(address: &Address, trust: &Trust, limit: Duration) -> Result<Socket, LinkError> {
    let wire = wire(address, trust, limit).await?;
    let config = WebSocketConfig::default()
        .max_message_size(Some(LARGEST_MESSAGE))
        .max_frame_size(Some(LARGEST_MESSAGE));

    client_async_with_config(address.websocket(), wire, Some(config))
        .await
        .map(|(socket, _)| socket)
        .map_err(|error| turned_away(address, error))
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
    let location = response
        .headers()
        .get(LOCATION)
        .and_then(|location| location.to_str().ok());

    refusal(address, response.status().as_u16(), location)
}

pub fn refusal(address: Address, status: u16, location: Option<&str>) -> LinkError {
    match (status, location) {
        (401 | 403, _) => LinkError::Unauthorised(address),
        (502 | 504, _) => LinkError::NothingBehindProxy(address),

        (300..=399, Some(location)) => LinkError::Redirected {
            address,
            location: location.to_owned(),
        },

        (400 | 429 | 500..=599, _) => LinkError::TurnedDown { address, status },

        _ => LinkError::NotAPrintersServer(address),
    }
}

#[cfg(test)]
mod tests;
