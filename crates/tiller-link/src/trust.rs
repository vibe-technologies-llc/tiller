use std::{io, sync::Arc};

use tokio::net::TcpStream;
use tokio_rustls::{
    TlsConnector,
    client::TlsStream,
    rustls::{
        CertificateError, ClientConfig, Error as TlsError, OtherError, RootCertStore,
        crypto::{CryptoProvider, ring},
        pki_types::ServerName,
    },
};

use crate::{Address, LinkError, Vouching};

#[derive(Clone)]
pub struct Trust {
    public: TlsConnector,
    home: Option<(Address, TlsConnector)>,
}

impl Trust {
    pub fn in_public_authorities() -> Result<Self, LinkError> {
        Self::in_authorities(public_authorities())
    }

    pub fn in_authorities(authorities: RootCertStore) -> Result<Self, LinkError> {
        Ok(Self {
            public: connector(authorities)?,
            home: None,
        })
    }

    pub fn vouched(vouching: &Vouching) -> Result<Self, LinkError> {
        let mut trust = Self::in_public_authorities()?;

        if let Some((home, own)) = vouching.home() {
            let mut authorities = public_authorities();

            for certificate in own.certificates() {
                authorities
                    .add(certificate)
                    .map_err(LinkError::EncryptionUnavailable)?;
            }

            trust.home = Some((home.clone(), connector(authorities)?));
        }

        Ok(trust)
    }

    pub fn in_public_authorities_alone(&self) -> Self {
        Self {
            public: self.public.clone(),
            home: None,
        }
    }

    fn for_the_server_at(&self, address: &Address) -> &TlsConnector {
        match &self.home {
            Some((home, connector)) if home.is_the_same_server(address) => connector,
            _ => &self.public,
        }
    }

    pub async fn encrypt(
        &self,
        address: &Address,
        stream: TcpStream,
    ) -> Result<TlsStream<TcpStream>, LinkError> {
        let name = ServerName::try_from(address.host().to_owned())
            .map_err(|_| LinkError::CertificateForAnotherName(address.clone()))?;

        self.for_the_server_at(address)
            .connect(name, stream)
            .await
            .map_err(|error| refusal(address.clone(), error))
    }
}

fn public_authorities() -> RootCertStore {
    webpki_roots::TLS_SERVER_ROOTS.iter().cloned().collect()
}

fn connector(authorities: RootCertStore) -> Result<TlsConnector, LinkError> {
    let config = ClientConfig::builder_with_provider(provider())
        .with_safe_default_protocol_versions()
        .map_err(LinkError::EncryptionUnavailable)?
        .with_root_certificates(authorities)
        .with_no_client_auth();

    Ok(TlsConnector::from(Arc::new(config)))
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

        Some(TlsError::InvalidCertificate(
            CertificateError::UnknownIssuer | CertificateError::BadSignature,
        )) => LinkError::AuthorityUnknown(address),

        Some(TlsError::InvalidCertificate(CertificateError::Other(OtherError(found))))
            if matches!(
                found.downcast_ref::<webpki::Error>(),
                Some(webpki::Error::CaUsedAsEndEntity)
            ) =>
        {
            LinkError::AuthorityShownAsTheServer(address)
        }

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
