use std::{
    io::{self, Read as _, Write as _},
    net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream},
    time::Duration,
};

use tiller_config::ServerSection;

use crate::ServerError;

const PATIENCE: Duration = Duration::from_secs(5);
const STATUS_LINE: &str = "HTTP/1.1 200";
const FIRST_FAULT_OF_THE_SERVER: u16 = 500;

pub fn healthcheck(section: &ServerSection) -> Result<(), ServerError> {
    let address = SocketAddr::new(reachable_from_here(section.address), section.port);

    let status =
        status_told_on(address).map_err(|source| ServerError::NoAnswer { address, source })?;

    if status < FIRST_FAULT_OF_THE_SERVER {
        Ok(())
    } else {
        Err(ServerError::OutOfOrder { address, status })
    }
}

fn reachable_from_here(address: IpAddr) -> IpAddr {
    if address.is_unspecified() {
        Ipv4Addr::LOCALHOST.into()
    } else {
        address
    }
}

fn status_told_on(address: SocketAddr) -> io::Result<u16> {
    let request =
        format!("GET /server/info HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n");
    let mut stream = TcpStream::connect_timeout(&address, PATIENCE)?;

    stream.set_read_timeout(Some(PATIENCE))?;
    stream.set_write_timeout(Some(PATIENCE))?;

    stream.write_all(request.as_bytes())?;

    let mut start = [0; STATUS_LINE.len()];

    stream.read_exact(&mut start)?;

    str::from_utf8(&start)
        .ok()
        .and_then(|start| start.strip_prefix("HTTP/1.1 ")?.parse().ok())
        .ok_or_else(|| io::ErrorKind::InvalidData.into())
}

#[cfg(test)]
mod tests {
    use std::{net::TcpListener, thread};

    use super::*;

    fn answering(answer: &'static str) -> ServerSection {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();

        thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut asked = [0; 1024];

            assert!(stream.read(&mut asked).unwrap() > 0);

            stream.write_all(answer.as_bytes()).unwrap();
        });

        ServerSection {
            port,
            ..ServerSection::default()
        }
    }

    #[test]
    fn a_server_that_answers_is_well_even_if_it_asks_for_a_sign_in() {
        assert!(healthcheck(&answering("HTTP/1.1 200 OK\r\n\r\n{}")).is_ok());
        assert!(healthcheck(&answering("HTTP/1.1 401 Unauthorized\r\n\r\n")).is_ok());
    }

    #[test]
    fn a_server_that_fails_or_says_something_else_is_not() {
        assert!(matches!(
            healthcheck(&answering("HTTP/1.1 503 Service Unavailable\r\n\r\n")),
            Err(ServerError::OutOfOrder { status: 503, .. })
        ));
        assert!(matches!(
            healthcheck(&answering("SSH-2.0-OpenSSH_9.2p1\r\n")),
            Err(ServerError::NoAnswer { .. })
        ));
    }

    #[test]
    fn where_nobody_listens_nobody_answers() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();

        drop(listener);

        let section = ServerSection {
            port,
            ..ServerSection::default()
        };

        assert!(matches!(
            healthcheck(&section),
            Err(ServerError::NoAnswer { .. })
        ));
    }
}
