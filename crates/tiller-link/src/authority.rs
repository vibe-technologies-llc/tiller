use std::{fmt::Write as _, sync::Arc, time::Duration};

use base64::{Engine as _, prelude::BASE64_STANDARD};
use sha2::{Digest as _, Sha256};
use tokio_rustls::rustls::{
    RootCertStore,
    pki_types::{CertificateDer, PrivateKeyDer, pem::PemObject as _},
};
use x509_parser::{certificate::X509Certificate, parse_x509_certificate};

use crate::{Address, AuthorityError};

const PEM_BEGINNING: &[u8] = b"-----BEGIN";
const PEM_OF_A_PRIVATE_KEY: &[u8] = b"PRIVATE KEY-----";
const BEGIN_CERTIFICATE: &str = "-----BEGIN CERTIFICATE-----\n";
const END_CERTIFICATE: &str = "-----END CERTIFICATE-----\n";
const PEM_LINE: usize = 64;
const LONGEST_NAME: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Authority {
    pub name: String,
    pub until: Duration,
    pub fingerprint: String,
    certificate: CertificateDer<'static>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Authorities(Arc<[Authority]>);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Vouching(Option<(Address, Authorities)>);

#[derive(Clone, Copy)]
enum Dates {
    HoldingAt(Duration),
    AsKept,
}

impl Authorities {
    pub const LARGEST_FILE: usize = 64 * 1024;

    pub fn read(file: &[u8], now: Duration) -> Result<Self, AuthorityError> {
        if file.len() > Self::LARGEST_FILE {
            return Err(AuthorityError::TooLarge);
        }

        Self::of(&certificates_in(file)?, Dates::HoldingAt(now))
    }

    pub fn kept(pem: &str) -> Result<Self, AuthorityError> {
        Self::of(&certificates_in(pem.as_bytes())?, Dates::AsKept)
    }

    fn of(certificates: &[CertificateDer<'static>], dates: Dates) -> Result<Self, AuthorityError> {
        certificates
            .iter()
            .map(|certificate| Authority::of(certificate, dates))
            .collect::<Result<Vec<_>, _>>()
            .map(|authorities| Self(authorities.into()))
    }

    pub fn listed(&self) -> &[Authority] {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn to_pem(&self) -> String {
        self.0.iter().map(Authority::to_pem).collect()
    }

    pub(crate) fn certificates(&self) -> impl Iterator<Item = CertificateDer<'static>> {
        self.0.iter().map(|authority| authority.certificate.clone())
    }
}

impl Authority {
    fn of(certificate: &CertificateDer<'static>, dates: Dates) -> Result<Self, AuthorityError> {
        let parsed = whole_certificate(certificate).ok_or(AuthorityError::Unreadable)?;
        let name = name_of(&parsed);

        if !may_vouch(&parsed) {
            return Err(AuthorityError::NotAnAuthority(name));
        }

        let validity = parsed.validity();
        let from = since_the_epoch(validity.not_before.timestamp());
        let until = since_the_epoch(validity.not_after.timestamp());

        if let Dates::HoldingAt(now) = dates {
            if now > until {
                return Err(AuthorityError::Expired(name));
            }

            if now < from {
                return Err(AuthorityError::NotValidYet(name));
            }
        }

        if let Err(source) = RootCertStore::empty().add(certificate.clone()) {
            return Err(AuthorityError::Unusable { name, source });
        }

        Ok(Self {
            name,
            until,
            fingerprint: fingerprint_of(certificate),
            certificate: certificate.clone(),
        })
    }

    fn to_pem(&self) -> String {
        let encoded = BASE64_STANDARD.encode(&self.certificate);
        let mut pem = BEGIN_CERTIFICATE.to_owned();
        let mut rest = encoded.as_str();

        while !rest.is_empty() {
            let (line, after) = rest.split_at(rest.len().min(PEM_LINE));

            pem.push_str(line);
            pem.push('\n');
            rest = after;
        }

        pem.push_str(END_CERTIFICATE);
        pem
    }
}

impl Vouching {
    pub fn at_home(home: Address, authorities: Authorities) -> Self {
        Self((!authorities.is_empty()).then_some((home, authorities)))
    }

    pub(crate) fn home(&self) -> Option<(&Address, &Authorities)> {
        self.0
            .as_ref()
            .map(|(home, authorities)| (home, authorities))
    }
}

fn certificates_in(file: &[u8]) -> Result<Vec<CertificateDer<'static>>, AuthorityError> {
    let holds = |wanted: &[u8]| file.windows(wanted.len()).any(|window| window == wanted);

    if !holds(PEM_BEGINNING) {
        return one_in_der(file).map(|certificate| vec![certificate]);
    }

    if holds(PEM_OF_A_PRIVATE_KEY) {
        return Err(AuthorityError::PrivateKey);
    }

    let found = CertificateDer::pem_slice_iter(file)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| AuthorityError::Unreadable)?;

    if found.is_empty() {
        return Err(AuthorityError::NoCertificate);
    }

    Ok(found)
}

fn one_in_der(file: &[u8]) -> Result<CertificateDer<'static>, AuthorityError> {
    if whole_certificate(file).is_some() {
        Ok(CertificateDer::from(file.to_vec()))
    } else if PrivateKeyDer::try_from(file).is_ok() {
        Err(AuthorityError::PrivateKey)
    } else {
        Err(AuthorityError::NoCertificate)
    }
}

fn whole_certificate(der: &[u8]) -> Option<X509Certificate<'_>> {
    parse_x509_certificate(der)
        .ok()
        .filter(|(rest, _)| rest.is_empty())
        .map(|(_, certificate)| certificate)
}

fn may_vouch(certificate: &X509Certificate<'_>) -> bool {
    let may_sign_certificates = match certificate.key_usage() {
        Ok(Some(usage)) => usage.value.key_cert_sign(),
        Ok(None) => true,
        Err(_) => false,
    };

    certificate.is_ca() && may_sign_certificates
}

fn name_of(certificate: &X509Certificate<'_>) -> String {
    let subject = certificate.subject();
    let common = subject
        .iter_common_name()
        .find_map(|name| name.as_str().ok());

    let written = common.map_or_else(|| subject.to_string(), str::to_owned);

    written
        .chars()
        .filter(|letter| !letter.is_control() && !is_unseen(*letter))
        .take(LONGEST_NAME)
        .collect()
}

fn is_unseen(letter: char) -> bool {
    matches!(letter, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

fn since_the_epoch(seconds: i64) -> Duration {
    Duration::from_secs(u64::try_from(seconds).unwrap_or_default())
}

fn fingerprint_of(certificate: &CertificateDer<'_>) -> String {
    let digest = Sha256::digest(certificate);

    digest.iter().fold(String::new(), |mut written, byte| {
        let separator = if written.is_empty() { "" } else { ":" };
        let _a_string_takes_everything = write!(written, "{separator}{byte:02X}");

        written
    })
}

#[cfg(test)]
mod tests;
