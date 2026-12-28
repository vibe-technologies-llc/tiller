use std::{
    net::SocketAddr,
    sync::{
        Arc,
        mpsc::{Sender, channel},
    },
};

use base64::{Engine as _, prelude::BASE64_STANDARD};
use rcgen::{
    BasicConstraints, CertificateParams, CertifiedIssuer, DnType, IsCa, KeyPair, KeyUsagePurpose,
    date_time_ymd,
};
use tiller_mobile::{MobileError, PrinterArea, PrinterConnection, PrinterListener};
use tokio::{
    io::copy_bidirectional,
    net::{TcpListener, TcpStream},
    runtime::{Builder, Runtime},
};
use tokio_rustls::{
    TlsAcceptor,
    rustls::{
        ServerConfig,
        crypto::ring,
        pki_types::{CertificateDer, PrivateKeyDer},
    },
};

use crate::bench::{Bench, Phone};

type Home = CertifiedIssuer<'static, KeyPair>;

struct Shown {
    chain: Vec<CertificateDer<'static>>,
    key: PrivateKeyDer<'static>,
}

struct Proxy {
    port: u16,
    _runtime: Runtime,
}

struct Telling(Sender<Vec<PrinterArea>>);

impl PrinterListener for Telling {
    fn changed(&self, areas: Vec<PrinterArea>) {
        let _the_test_may_be_over = self.0.send(areas);
    }
}

fn pem(label: &str, der: &[u8]) -> String {
    let encoded = BASE64_STANDARD.encode(der);

    format!("-----BEGIN {label}-----\n{encoded}\n-----END {label}-----\n")
}

fn authority(name: &str) -> Home {
    let mut parameters = CertificateParams::default();

    parameters.distinguished_name.push(DnType::CommonName, name);
    parameters.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    parameters.key_usages = vec![KeyUsagePurpose::KeyCertSign];

    CertifiedIssuer::self_signed(parameters, KeyPair::generate().unwrap()).unwrap()
}

fn named(name: &str) -> CertificateParams {
    CertificateParams::new([name.to_owned()]).unwrap()
}

fn signed_for(parameters: &CertificateParams, issuer: &Home) -> Shown {
    let key = KeyPair::generate().unwrap();
    let certificate = parameters.signed_by(&key, issuer).unwrap();

    Shown {
        chain: vec![certificate.der().clone()],
        key: PrivateKeyDer::Pkcs8(key.serialize_der().into()),
    }
}

#[expect(deprecated)]
fn acceptor(shown: Shown) -> TlsAcceptor {
    let config = ServerConfig::builder_with_provider(Arc::new(ring::default_provider()))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(shown.chain, shown.key)
        .unwrap();

    TlsAcceptor::from(Arc::new(config))
}

impl Proxy {
    fn in_front_of(backend: SocketAddr, shown: Shown) -> Self {
        let runtime = Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .unwrap();
        let listener = runtime
            .block_on(TcpListener::bind(("127.0.0.1", 0)))
            .unwrap();
        let port = listener.local_addr().unwrap().port();
        let acceptor = acceptor(shown);

        runtime.spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let acceptor = acceptor.clone();

                tokio::spawn(async move {
                    let Ok(mut encrypted) = acceptor.accept(stream).await else {
                        return;
                    };
                    let Ok(mut upstream) = TcpStream::connect(backend).await else {
                        return;
                    };

                    let _closed = copy_bidirectional(&mut encrypted, &mut upstream).await;
                });
            }
        });

        Self {
            port,
            _runtime: runtime,
        }
    }

    fn address(&self) -> String {
        format!("https://localhost:{}", self.port)
    }
}

fn phone_at(address: String) -> Phone {
    let (tell, heard) = channel();
    let printer = PrinterConnection::new(
        "Shed".to_owned(),
        address,
        None,
        None,
        None,
        None,
        Box::new(Telling(tell)),
    )
    .unwrap();

    Phone { printer, heard }
}

fn has_unknown_authority(printer: &PrinterConnection) -> bool {
    printer.standing().banner.is_some_and(|banner| {
        banner
            .explanation
            .is_some_and(|words| words.contains("Certificate authority"))
    })
}

#[test]
fn a_printer_with_an_authority_of_its_own_is_refused_without_it_and_reached_with_it() {
    let bench = Bench::start();
    let home = authority("Home");

    let proxy = Proxy::in_front_of(bench.address(), signed_for(&named("localhost"), &home));

    let phone = phone_at(proxy.address());

    phone.printer.connect().unwrap();
    phone.hears(
        "the refusal for an unknown authority",
        has_unknown_authority,
    );

    assert_ne!(phone.printer.standing().headline, "Ready");

    phone.printer.disconnect();
    phone
        .printer
        .trust_the_authorities(Some(pem("CERTIFICATE", home.der())))
        .unwrap();
    phone.printer.connect().unwrap();
    phone.hears("the printer reached with its authority", |printer| {
        printer.standing().headline == "Ready"
    });

    let another = phone_at(proxy.address());

    another.printer.connect().unwrap();
    another.hears(
        "another connection gets no trust from the first",
        has_unknown_authority,
    );
    another.printer.disconnect();

    phone.printer.disconnect();
    phone.printer.trust_the_authorities(None).unwrap();
    phone.printer.connect().unwrap();
    phone.hears(
        "clearing the authority refuses the printer again",
        has_unknown_authority,
    );
    phone.printer.disconnect();
}

#[test]
fn a_wrong_authority_is_refused_in_a_finished_sentence_and_bad_server_certificates_still_fail() {
    let bench = Bench::start();
    let home = authority("Home");
    let key = KeyPair::generate().unwrap();

    let server_certificate = named("localhost").signed_by(&key, &home).unwrap();
    let mut expired_ca = CertificateParams::default();

    expired_ca
        .distinguished_name
        .push(DnType::CommonName, "Old");
    expired_ca.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    expired_ca.key_usages = vec![KeyUsagePurpose::KeyCertSign];
    expired_ca.not_before = date_time_ymd(2001, 1, 1);
    expired_ca.not_after = date_time_ymd(2002, 1, 1);

    let old = CertifiedIssuer::self_signed(expired_ca, KeyPair::generate().unwrap()).unwrap();
    let phone = phone_at("https://localhost:7125".to_owned());

    for wrong in [
        String::new(),
        "not a certificate".to_owned(),
        pem("PRIVATE KEY", &key.serialize_der()),
        pem("CERTIFICATE", server_certificate.der()),
        pem("CERTIFICATE", old.der()),
    ] {
        let problem = phone
            .printer
            .trust_the_authorities(Some(wrong))
            .unwrap_err();
        let words = problem.to_string();

        assert!(matches!(problem, MobileError::UnfitAuthority(_)), "{words}");
        assert!(
            words.chars().next().is_some_and(char::is_uppercase),
            "{words}"
        );
        assert!(words.ends_with('.'), "{words}");
    }

    phone
        .printer
        .trust_the_kept_authorities(pem("CERTIFICATE", old.der()))
        .unwrap();

    let mut expired_server = named("localhost");

    expired_server.not_before = date_time_ymd(2001, 1, 1);
    expired_server.not_after = date_time_ymd(2002, 1, 1);

    let expired_proxy = Proxy::in_front_of(bench.address(), signed_for(&expired_server, &home));
    let phone = phone_at(expired_proxy.address());

    phone
        .printer
        .trust_the_authorities(Some(pem("CERTIFICATE", home.der())))
        .unwrap();
    phone.printer.connect().unwrap();
    phone.hears("the expired server certificate is refused", |printer| {
        printer.standing().banner.is_some_and(|banner| {
            banner
                .explanation
                .is_some_and(|words| words.contains("expired"))
        })
    });
    phone.printer.disconnect();
}
