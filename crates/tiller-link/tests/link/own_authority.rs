use std::{future::pending, sync::Arc, time::Duration};

use rcgen::{
    BasicConstraints, CertificateParams, CertifiedIssuer, IsCa, KeyPair, KeyUsagePurpose,
    date_time_ymd,
};
use tiller_client::SessionOptions;
use tiller_link::{
    Address, Authorities, Carry, Errand, Fetch, Haul, Link, LinkError, LinkOptions, Load, Pieces,
    Standing, Vouching, Wanted,
};
use tiller_protocol::calls::server::ClientKind;
use tokio::{
    io::{AsyncReadExt as _, AsyncWriteExt as _},
    net::TcpListener,
    task::JoinHandle,
    time::timeout,
};
use tokio_rustls::{
    TlsAcceptor,
    rustls::{
        ServerConfig,
        crypto::ring,
        pki_types::{CertificateDer, PrivateKeyDer},
    },
};
use tokio_tungstenite::accept_async;

use crate::{
    held_port::HeldPort,
    pretend::{PATIENCE, quick},
};

const BODY: &[u8] = b"benchy";

type Home = CertifiedIssuer<'static, KeyPair>;

struct Shown {
    chain: Vec<CertificateDer<'static>>,
    key: PrivateKeyDer<'static>,
}

fn authority() -> Home {
    let mut parameters = CertificateParams::default();

    parameters.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    parameters.key_usages = vec![KeyUsagePurpose::KeyCertSign];

    CertifiedIssuer::self_signed(parameters, KeyPair::generate().unwrap()).unwrap()
}

fn trusted(authority: &Home) -> Authorities {
    Authorities::read(authority.der(), Duration::from_secs(1_700_000_000)).unwrap()
}

fn signed_for(parameters: &CertificateParams, authority: &Home) -> Shown {
    let key = KeyPair::generate().unwrap();
    let certificate = parameters.signed_by(&key, authority).unwrap();

    Shown {
        chain: vec![certificate.der().clone()],
        key: PrivateKeyDer::Pkcs8(key.serialize_der().into()),
    }
}

fn named(name: &str) -> CertificateParams {
    CertificateParams::new([name.to_owned()]).unwrap()
}

fn localhost(authority: &Home) -> Shown {
    signed_for(&named("localhost"), authority)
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

async fn files_behind(shown: Shown) -> (Address, JoinHandle<()>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let acceptor = acceptor(shown);

    let serving = tokio::spawn(async move {
        loop {
            let (stream, _) = listener.accept().await.unwrap();
            let Ok(mut stream) = acceptor.accept(stream).await else {
                continue;
            };
            let mut asked = Vec::new();

            while !asked.ends_with(b"\r\n\r\n") {
                asked.push(stream.read_u8().await.unwrap());
            }

            let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", BODY.len());

            stream.write_all(head.as_bytes()).await.unwrap();
            stream.write_all(BODY).await.unwrap();

            let _the_client_may_be_gone_already = stream.shutdown().await;
        }
    });

    (
        format!("https://localhost:{port}").parse().unwrap(),
        serving,
    )
}

async fn fetched(address: &Address, vouching: Vouching) -> Result<Vec<u8>, LinkError> {
    Fetch::start(Wanted {
        address: address.clone(),
        vouching,
        path: "/file".to_owned(),
        largest: 100,
        limit: PATIENCE,
        pass: None,
        errand: Errand::Whole,
    })
    .unwrap()
    .finish()
    .await
}

fn at(address: &Address, authorities: Authorities) -> Vouching {
    Vouching::at_home(address.clone(), authorities)
}

#[tokio::test]
async fn an_errand_is_let_in_with_the_owners_authority_and_not_without_it() {
    let home = authority();

    let (address, _serving) = files_behind(localhost(&home)).await;
    let with = fetched(&address, at(&address, trusted(&home))).await;
    let without = fetched(&address, Vouching::default()).await;
    let anothers = fetched(&address, at(&address, trusted(&authority()))).await;

    assert_eq!(with.unwrap(), BODY);
    assert!(matches!(without, Err(LinkError::AuthorityUnknown(_))));
    assert!(matches!(anothers, Err(LinkError::AuthorityUnknown(_))));
}

#[tokio::test]
async fn name_and_dates_are_checked_under_the_owners_authority_too() {
    let home = authority();
    let mut expired = named("localhost");

    expired.not_before = date_time_ymd(2001, 1, 1);
    expired.not_after = date_time_ymd(2002, 1, 1);

    let (elsewhere, _serving) = files_behind(signed_for(&named("other.example"), &home)).await;
    let (old, _also_serving) = files_behind(signed_for(&expired, &home)).await;

    let wrong_name = fetched(&elsewhere, at(&elsewhere, trusted(&home))).await;
    let out_of_date = fetched(&old, at(&old, trusted(&home))).await;

    assert!(matches!(
        wrong_name,
        Err(LinkError::CertificateForAnotherName(_))
    ));
    assert!(matches!(out_of_date, Err(LinkError::CertificateExpired(_))));
}

#[tokio::test]
async fn an_authority_shown_as_the_servers_own_certificate_is_told_apart() {
    let mut parameters = named("localhost");

    parameters.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);

    let key = KeyPair::generate().unwrap();
    let certificate = parameters.self_signed(&key).unwrap();

    let shown = Shown {
        chain: vec![certificate.der().clone()],
        key: PrivateKeyDer::Pkcs8(key.serialize_der().into()),
    };

    let (address, _serving) = files_behind(shown).await;
    let found = fetched(&address, Vouching::default()).await;

    assert!(matches!(
        found,
        Err(LinkError::AuthorityShownAsTheServer(_))
    ));
}

#[tokio::test]
async fn an_authority_is_for_the_server_it_was_added_for_alone() {
    let home = authority();

    let (address, _serving) = files_behind(localhost(&home)).await;
    let (another, _also_serving) = files_behind(localhost(&home)).await;
    let under_a_path: Address = format!("https://localhost:{}/voron", address.port())
        .parse()
        .unwrap();

    let at_home = fetched(&under_a_path, at(&address, trusted(&home))).await;
    let elsewhere = fetched(&another, at(&address, trusted(&home))).await;

    assert_eq!(at_home.unwrap(), BODY);
    assert!(matches!(elsewhere, Err(LinkError::AuthorityUnknown(_))));
}

#[tokio::test]
async fn a_file_is_moved_with_the_owners_authority() {
    let home = authority();

    let (address, _serving) = files_behind(localhost(&home)).await;
    let (pieces, _handed_over) = Pieces::handed_over();

    let carry = |vouching| {
        Carry::start(Haul {
            address: address.clone(),
            vouching,
            path: "/file".to_owned(),
            pass: None,
            load: Load::Read {
                into: pieces.clone(),
            },
            silence: PATIENCE,
            answers_within: PATIENCE,
        })
        .unwrap()
    };

    let without = carry(Vouching::default()).finish().await;
    let with = carry(at(&address, trusted(&home))).finish().await;

    assert!(matches!(without, Err(LinkError::AuthorityUnknown(_))));

    with.unwrap();
}

async fn sockets_behind(shown: Shown) -> (u16, JoinHandle<()>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let acceptor = acceptor(shown);

    let serving = tokio::spawn(async move {
        loop {
            let (stream, _) = listener.accept().await.unwrap();
            let Ok(stream) = acceptor.accept(stream).await else {
                continue;
            };

            tokio::spawn(async move {
                if let Ok(_held_open) = accept_async(stream).await {
                    pending::<()>().await;
                }
            });
        }
    });

    (port, serving)
}

async fn standing_of(options: LinkOptions) -> Standing {
    let (link, updates) = Link::start(options).unwrap();

    loop {
        match link.standing() {
            Standing::Connecting { .. } | Standing::Closed => {
                timeout(PATIENCE, updates.next()).await.unwrap().unwrap();
            }

            standing => return standing,
        }
    }
}

fn options(address: &str, authorities: Authorities) -> LinkOptions {
    let session = SessionOptions::new("test", "0", ClientKind::Desktop);

    LinkOptions {
        authorities,
        timing: quick(),
        ..LinkOptions::new(address.parse().unwrap(), session)
    }
}

#[tokio::test]
async fn the_socket_is_opened_with_the_owners_authority() {
    let home = authority();

    let (port, _serving) = sockets_behind(localhost(&home)).await;
    let address = format!("https://localhost:{port}");

    let with = standing_of(options(&address, trusted(&home))).await;
    let without = standing_of(options(&address, Authorities::default())).await;

    assert!(matches!(with, Standing::Connected(_)), "{with:?}");
    assert!(
        matches!(&without, Standing::Waiting { problem, .. }
            if matches!(**problem, LinkError::AuthorityUnknown(_))),
        "{without:?}"
    );
}

#[tokio::test]
async fn the_address_outside_is_not_vouched_for_by_the_owners_authority() {
    let home = authority();
    let nobody_at_home = HeldPort::take();

    let (port, _serving) = sockets_behind(localhost(&home)).await;
    let mut options = options(
        &format!("https://localhost:{}", nobody_at_home.number),
        trusted(&home),
    );

    options.away = Some(format!("https://localhost:{port}").parse().unwrap());

    let standing = standing_of(options).await;

    let Standing::Waiting { problem, .. } = standing else {
        panic!("{standing:?}");
    };

    assert!(
        matches!(problem.from_outside(), Some(LinkError::AuthorityUnknown(_))),
        "{problem:?}"
    );
}
