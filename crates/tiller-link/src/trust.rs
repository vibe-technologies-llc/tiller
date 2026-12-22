use std::{io, sync::Arc};

use tokio::net::TcpStream;
use tokio_rustls::{
    TlsConnector,
    client::TlsStream,
    rustls::{
        CertificateError, ClientConfig, Error as TlsError, RootCertStore,
        crypto::{CryptoProvider, ring},
        pki_types::ServerName,
    },
};

use crate::{Address, LinkError};

#[derive(Clone)]
pub struct Trust(TlsConnector);

impl Trust {
    pub fn in_public_authorities() -> Result<Self, LinkError> {
        Self::in_authorities(webpki_roots::TLS_SERVER_ROOTS.iter().cloned().collect())
    }

    pub fn in_authorities(authorities: RootCertStore) -> Result<Self, LinkError> {
        let config = ClientConfig::builder_with_provider(provider())
            .with_safe_default_protocol_versions()
            .map_err(LinkError::EncryptionUnavailable)?
            .with_root_certificates(authorities)
            .with_no_client_auth();

        Ok(Self(TlsConnector::from(Arc::new(config))))
    }

    pub async fn encrypt(
        &self,
        address: &Address,
        stream: TcpStream,
    ) -> Result<TlsStream<TcpStream>, LinkError> {
        let name = ServerName::try_from(address.host().to_owned())
            .map_err(|_| LinkError::CertificateForAnotherName(address.clone()))?;

        self.0
            .connect(name, stream)
            .await
            .map_err(|error| refusal(address.clone(), error))
    }
}

#[expect(deprecated)]
pub fn provider() -> Arc<CryptoProvider> {
    Arc::new(ring::default_provider())
}

fn refusal(address: Address, error: io::Error) -> LinkError {
    let found = error
        .get_ref()
        .and_then(|inner| inner.downcast_ref::<TlsError>())
        .cloned();

    match found {
        Some(TlsError::InvalidCertificate(
            CertificateError::Expired | CertificateError::ExpiredContext { .. },
        )) => LinkError::CertificateExpired(address),

        Some(TlsError::InvalidCertificate(
            CertificateError::NotValidYet | CertificateError::NotValidYetContext { .. },
        )) => LinkError::CertificateNotValidYet(address),

        Some(TlsError::InvalidCertificate(
            CertificateError::NotValidForName | CertificateError::NotValidForNameContext { .. },
        )) => LinkError::CertificateForAnotherName(address),

        Some(source @ (TlsError::InvalidCertificate(_) | TlsError::NoCertificatesPresented)) => {
            LinkError::CertificateNotTrusted { address, source }
        }

        Some(TlsError::InvalidMessage(_)) => LinkError::NotEncrypted(address),
        _ => LinkError::EncryptionFailed {
            address,
            source: error,
        },
    }
}
