use std::{
    io,
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
};

use rustix::io::Errno;
use tiller_config::ConfigFile;
use tokio::net::TcpListener;

use crate::ServerError;

#[derive(Clone, Copy, Debug)]
pub struct ListeningAddress {
    asked: SocketAddr,
    is_the_owners: bool,
}

impl ListeningAddress {
    pub fn of(file: &ConfigFile) -> Self {
        let server = &file.config.server;
        let is_the_owners = file
            .written
            .get("server")
            .is_some_and(|written| written.contains_key("address"));

        Self {
            asked: SocketAddr::new(server.address, server.port),
            is_the_owners,
        }
    }

    pub async fn listen(self) -> Result<(TcpListener, SocketAddr), ServerError> {
        let (listener, _) = self
            .listen_by(async |address| TcpListener::bind(address).await)
            .await?;
        let address = listener
            .local_addr()
            .map_err(|source| ServerError::Listen {
                address: self.asked,
                source,
            })?;

        Ok((listener, address))
    }

    async fn listen_by<T>(
        self,
        bind: impl AsyncFn(SocketAddr) -> io::Result<T>,
    ) -> Result<(T, SocketAddr), ServerError> {
        let failed_on = |address| move |source| ServerError::Listen { address, source };

        let error = match bind(self.asked).await {
            Ok(listener) => return Ok((listener, self.asked)),
            Err(error) => error,
        };
        let Some(address) = self.instead_after(&error) else {
            return Err(failed_on(self.asked)(error));
        };

        let listener = bind(address).await.map_err(failed_on(address))?;

        tracing::warn!(%error, "this computer has no IPv6, so only IPv4 is listened on");

        Ok((listener, address))
    }

    fn instead_after(self, error: &io::Error) -> Option<SocketAddr> {
        let is_the_family_missing = matches!(
            Errno::from_io_error(error),
            Some(Errno::AFNOSUPPORT | Errno::ADDRNOTAVAIL)
        );
        let is_ours_to_change = !self.is_the_owners && self.asked.ip() == Ipv6Addr::UNSPECIFIED;

        (is_ours_to_change && is_the_family_missing)
            .then(|| SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), self.asked.port()))
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, fs};

    use super::*;

    const EVERY_ADDRESS: &str = "[::]:7125";
    const EVERY_ADDRESS_OF_IPV4: &str = "0.0.0.0:7125";

    fn address(text: &str) -> SocketAddr {
        text.parse().unwrap()
    }

    fn configured(text: &str) -> ListeningAddress {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("tiller.toml");

        fs::write(&path, text).unwrap();

        ListeningAddress::of(&ConfigFile::load(&path).unwrap())
    }

    async fn listened(
        wanted: ListeningAddress,
        failure_on_ipv6: Option<Errno>,
    ) -> (Result<SocketAddr, ServerError>, Vec<SocketAddr>) {
        let tried = RefCell::new(Vec::new());

        let listening = wanted
            .listen_by(async |address| {
                tried.borrow_mut().push(address);

                match failure_on_ipv6 {
                    Some(failure) if address.is_ipv6() => Err(failure.into()),
                    _ => Ok(()),
                }
            })
            .await;

        (listening.map(|((), address)| address), tried.into_inner())
    }

    #[tokio::test]
    async fn where_ipv6_is_there_it_is_listened_on() {
        let (listening, tried) = listened(configured(""), None).await;

        assert_eq!(listening.unwrap(), address(EVERY_ADDRESS));
        assert_eq!(tried, [address(EVERY_ADDRESS)]);
    }

    #[tokio::test]
    async fn where_ipv6_is_not_there_ipv4_is_listened_on() {
        for failure in [Errno::AFNOSUPPORT, Errno::ADDRNOTAVAIL] {
            let (listening, tried) = listened(configured(""), Some(failure)).await;

            assert_eq!(listening.unwrap(), address(EVERY_ADDRESS_OF_IPV4));
            assert_eq!(
                tried,
                [address(EVERY_ADDRESS), address(EVERY_ADDRESS_OF_IPV4)]
            );
        }
    }

    #[tokio::test]
    async fn an_address_the_owner_set_is_never_changed() {
        for text in [
            "[server]\naddress = \"::\"\n",
            "[server]\naddress = \"::1\"\n",
        ] {
            let (listening, tried) = listened(configured(text), Some(Errno::AFNOSUPPORT)).await;

            assert!(
                matches!(listening, Err(ServerError::Listen { .. })),
                "{text}"
            );
            assert_eq!(tried.len(), 1, "{text}");
        }
    }

    #[tokio::test]
    async fn a_port_in_use_is_an_error_and_nothing_else_is_tried() {
        let (listening, tried) = listened(configured(""), Some(Errno::ADDRINUSE)).await;

        assert!(matches!(
            listening,
            Err(ServerError::Listen { address: refused, .. }) if refused == address(EVERY_ADDRESS)
        ));
        assert_eq!(tried, [address(EVERY_ADDRESS)]);
    }

    #[tokio::test]
    async fn a_zero_port_reports_the_port_the_listener_received() {
        let wanted = configured("[server]\naddress = \"127.0.0.1\"\nport = 0\n");

        let (listener, listening) = wanted.listen().await.unwrap();

        assert_ne!(listening.port(), 0);
        assert_eq!(listener.local_addr().unwrap(), listening);
    }
}
