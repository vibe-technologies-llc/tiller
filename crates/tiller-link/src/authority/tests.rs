use std::time::Duration;

use rcgen::{
    BasicConstraints, CertificateParams, DnType, IsCa, KeyPair, KeyUsagePurpose, date_time_ymd,
};

use super::*;

const NOW: Duration = Duration::from_hours(24 * 365 * 56);

fn authority_named(name: &str) -> CertificateParams {
    let mut parameters = CertificateParams::default();

    parameters.distinguished_name.push(DnType::CommonName, name);
    parameters.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    parameters.key_usages = vec![KeyUsagePurpose::KeyCertSign];
    parameters.not_before = date_time_ymd(2001, 1, 1);
    parameters.not_after = date_time_ymd(2090, 1, 1);
    parameters
}

fn signed(parameters: &CertificateParams) -> rcgen::Certificate {
    parameters
        .self_signed(&KeyPair::generate().unwrap())
        .unwrap()
}

fn read(file: &[u8]) -> Result<Authorities, AuthorityError> {
    Authorities::read(file, NOW)
}

fn pem_of(certificate: &rcgen::Certificate) -> String {
    let authorities = read(certificate.der()).unwrap();

    authorities.to_pem()
}

#[test]
fn a_file_in_der_tells_its_name_until_when_it_holds_and_its_fingerprint() {
    let certificate = signed(&authority_named("Home"));

    let read = read(certificate.der()).unwrap();
    let [authority] = read.listed() else {
        panic!("one authority was expected");
    };

    assert_eq!(authority.name, "Home");
    assert_eq!(authority.until, Duration::from_hours(1_051_920));
    assert_eq!(authority.fingerprint.len(), 32 * 3 - 1);
    assert_eq!(authority.fingerprint, fingerprint_of(certificate.der()));
}

#[test]
fn every_certificate_of_a_pem_file_is_listed_and_kept() {
    let first = pem_of(&signed(&authority_named("First")));
    let second = pem_of(&signed(&authority_named("Second")));
    let file = format!("Bag Attributes\n{first}{second}");

    let read = read(file.as_bytes()).unwrap();
    let names: Vec<_> = read
        .listed()
        .iter()
        .map(|authority| &authority.name)
        .collect();

    assert_eq!(names, ["First", "Second"]);
    assert_eq!(Authorities::kept(&read.to_pem()).unwrap(), read);
}

#[test]
fn a_file_with_a_private_key_is_refused() {
    let key = KeyPair::generate().unwrap();
    let certificate = authority_named("Home").self_signed(&key).unwrap();
    let body = pem_of(&certificate);
    let with_the_key =
        format!("{body}-----BEGIN PRIVATE KEY-----\nAAAA\n-----END PRIVATE KEY-----\n");

    assert_eq!(
        read(with_the_key.as_bytes()),
        Err(AuthorityError::PrivateKey)
    );
    assert_eq!(read(&key.serialize_der()), Err(AuthorityError::PrivateKey));
}

#[test]
fn a_certificate_that_is_no_authority_is_refused() {
    let own = signed(&CertificateParams::new(["localhost".to_owned()]).unwrap());
    let mut signs_nothing = authority_named("Signs nothing");

    signs_nothing.key_usages = vec![KeyUsagePurpose::DigitalSignature];

    assert!(matches!(
        read(own.der()),
        Err(AuthorityError::NotAnAuthority(_))
    ));
    assert_eq!(
        read(signed(&signs_nothing).der()),
        Err(AuthorityError::NotAnAuthority("Signs nothing".to_owned()))
    );
}

#[test]
fn an_authority_out_of_date_is_refused_but_one_kept_is_still_read() {
    let mut old = authority_named("Old");

    old.not_after = date_time_ymd(2002, 1, 1);

    let mut early = authority_named("Early");

    early.not_before = date_time_ymd(2080, 1, 1);

    let old = signed(&old);
    let kept = Authorities::of(&[old.der().clone()], Dates::AsKept).unwrap();

    assert_eq!(
        read(old.der()),
        Err(AuthorityError::Expired("Old".to_owned()))
    );
    assert_eq!(
        read(signed(&early).der()),
        Err(AuthorityError::NotValidYet("Early".to_owned()))
    );
    assert_eq!(Authorities::kept(&kept.to_pem()).unwrap(), kept);
}

#[test]
fn what_is_no_certificate_is_refused() {
    let too_large = vec![b'a'; Authorities::LARGEST_FILE + 1];
    let broken = "-----BEGIN CERTIFICATE-----\nAAAA\n-----END CERTIFICATE-----\n";

    assert_eq!(read(&too_large), Err(AuthorityError::TooLarge));
    assert_eq!(read(b"hello"), Err(AuthorityError::NoCertificate));
    assert_eq!(read(b""), Err(AuthorityError::NoCertificate));
    assert_eq!(read(broken.as_bytes()), Err(AuthorityError::Unreadable));
}
