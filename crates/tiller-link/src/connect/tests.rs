use std::sync::Arc;

use futures_util::{SinkExt as _, StreamExt as _};
use rcgen::{CertificateParams, CertifiedKey, KeyPair, date_time_ymd, generate_simple_self_signed};
use tokio::{
    io::{AsyncReadExt as _, AsyncWriteExt as _},
    net::{TcpListener, TcpSocket},
    task::JoinHandle,
};
use tokio_rustls::{
    TlsAcceptor,
    rustls::{
        RootCertStore, ServerConfig,
        pki_types::{CertificateDer, PrivateKeyDer},
    },
};
use tokio_tungstenite::{
    accept_hdr_async,
    tungstenite::{
        Message,
        handshake::server::{Request, Response as Welcome},
    },
};

use super::*;
use crate::trust::provider;

const LIMIT: Duration = Duration::from_secs(10);

async fn listener() -> (TcpListener, u16) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();

    (listener, port)
}

async fn problem_at(address: &str) -> LinkError {
    let trust = Trust::in_public_authorities().unwrap();
    let address = address.parse().unwrap();

    match connect(&address, &trust, LIMIT).await {
        Ok(_) => panic!("{address} let the app in"),
        Err(problem) => problem,
    }
}

async fn problem_after_the_answer(answer: &'static str) -> LinkError {
    let (listener, port) = listener().await;

    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut asked = Vec::new();

        while !asked.ends_with(b"\r\n\r\n") {
            asked.push(stream.read_u8().await.unwrap());
        }

        stream.write_all(answer.as_bytes()).await.unwrap();
    });
    let problem = problem_at(&format!("127.0.0.1:{port}")).await;

    server.await.unwrap();
    problem
}

fn certificate_for(name: &str) -> CertifiedKey<KeyPair> {
    generate_simple_self_signed([name.to_owned()]).unwrap()
}

fn encrypted(shown: &CertifiedKey<KeyPair>) -> TlsAcceptor {
    let key = PrivateKeyDer::Pkcs8(shown.signing_key.serialize_der().into());
    let config = ServerConfig::builder_with_provider(provider())
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![shown.cert.der().clone()], key)
        .unwrap();

    TlsAcceptor::from(Arc::new(config))
}

fn trusting(certificate: &CertificateDer<'static>) -> Trust {
    let mut authorities = RootCertStore::empty();

    authorities.add(certificate.clone()).unwrap();
    Trust::in_authorities(authorities).unwrap()
}

async fn problem_with_the_certificate(shown: CertifiedKey<KeyPair>) -> LinkError {
    let (listener, port) = listener().await;
    let trust = trusting(shown.cert.der());
    let address = format!("https://localhost:{port}").parse().unwrap();

    let server = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();

        encrypted(&shown).accept(stream).await.is_err()
    });
    let problem = connect(&address, &trust, LIMIT).await.err().unwrap();

    assert!(server.await.unwrap());

    problem
}

#[tokio::test]
async fn a_printer_behind_an_encrypting_proxy_is_reached_under_its_path() {
    let shown = certificate_for("localhost");
    let trust = trusting(shown.cert.der());
    let (listener, port) = listener().await;
    let address = format!("https://localhost:{port}/voron").parse().unwrap();

    let server: JoinHandle<String> = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let stream = encrypted(&shown).accept(stream).await.unwrap();
        let mut path = String::new();

        #[allow(clippy::result_large_err)]
        let note_the_path = |request: &Request, welcome: Welcome| {
            request.uri().path().clone_into(&mut path);
            Ok(welcome)
        };
        let mut socket = accept_hdr_async(stream, note_the_path).await.unwrap();

        socket.send(Message::text("hello")).await.unwrap();
        path
    });
    let mut socket = connect(&address, &trust, LIMIT).await.unwrap();

    let heard = socket.next().await.unwrap().unwrap();

    assert_eq!(heard, Message::text("hello"));
    assert_eq!(server.await.unwrap(), "/voron/websocket");
}

#[tokio::test]
async fn a_certificate_is_refused_for_the_reason_it_is_wrong() {
    let mut expired = CertificateParams::new(["localhost".to_owned()]).unwrap();

    expired.not_before = date_time_ymd(2001, 1, 1);
    expired.not_after = date_time_ymd(2002, 1, 1);

    let mut early = CertificateParams::new(["localhost".to_owned()]).unwrap();

    early.not_before = date_time_ymd(3001, 1, 1);
    early.not_after = date_time_ymd(3002, 1, 1);

    let signed = |parameters: CertificateParams| {
        let signing_key = KeyPair::generate().unwrap();
        let cert = parameters.self_signed(&signing_key).unwrap();

        CertifiedKey { cert, signing_key }
    };

    assert!(matches!(
        problem_with_the_certificate(signed(expired)).await,
        LinkError::CertificateExpired(_)
    ));
    assert!(matches!(
        problem_with_the_certificate(signed(early)).await,
        LinkError::CertificateNotValidYet(_)
    ));
    assert!(matches!(
        problem_with_the_certificate(certificate_for("another.example")).await,
        LinkError::CertificateForAnotherName(_)
    ));
}

#[tokio::test]
async fn a_certificate_nobody_vouches_for_is_not_trusted() {
    let shown = certificate_for("localhost");
    let (listener, port) = listener().await;

    let server = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();

        encrypted(&shown).accept(stream).await.is_err()
    });
    let problem = problem_at(&format!("https://localhost:{port}")).await;

    assert!(matches!(problem, LinkError::AuthorityUnknown(_)));
    assert!(server.await.unwrap());
}

#[tokio::test]
async fn a_server_without_encryption_is_told_apart() {
    let (listener, port) = listener().await;

    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();

        stream
            .write_all(b"HTTP/1.1 400 Bad Request\r\n\r\n")
            .await
            .unwrap();
        stream
    });
    let problem = problem_at(&format!("https://localhost:{port}")).await;

    assert!(matches!(problem, LinkError::NotEncrypted(_)));

    drop(server.await.unwrap());
}

#[tokio::test]
async fn an_address_where_nothing_listens_refuses() {
    let bound_but_not_listening = TcpSocket::new_v4().unwrap();

    bound_but_not_listening
        .bind("127.0.0.1:0".parse().unwrap())
        .unwrap();

    let address = bound_but_not_listening.local_addr().unwrap();
    let _held = cfg!(target_os = "linux").then_some(bound_but_not_listening);
    let problem = problem_at(&address.to_string()).await;

    assert!(matches!(problem, LinkError::Refused(_)));
}

#[tokio::test]
async fn a_name_nobody_has_is_not_found() {
    let longer_than_a_label_may_be = "x".repeat(64);

    let problem = problem_at(&longer_than_a_label_may_be).await;

    assert!(matches!(problem, LinkError::NameNotFound { .. }));
}

#[tokio::test]
async fn a_server_that_never_answers_runs_out_of_time() {
    let (listener, port) = listener().await;
    let trust = Trust::in_public_authorities().unwrap();
    let address = format!("127.0.0.1:{port}").parse().unwrap();

    let problem = connect(&address, &trust, Duration::from_millis(50))
        .await
        .err();

    assert!(matches!(problem, Some(LinkError::TimedOut(_))));

    drop(listener);
}

#[tokio::test]
async fn what_answers_instead_of_a_printer_is_named() {
    let page = problem_after_the_answer("HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n").await;
    let missing = problem_after_the_answer("HTTP/1.1 404 Not Found\r\n\r\n").await;
    let something_else = problem_after_the_answer("SSH-2.0-OpenSSH_10.0\r\n").await;
    let locked = problem_after_the_answer("HTTP/1.1 401 Unauthorized\r\n\r\n").await;
    let hollow = problem_after_the_answer("HTTP/1.1 502 Bad Gateway\r\n\r\n").await;
    let full = problem_after_the_answer("HTTP/1.1 503 Service Unavailable\r\n\r\n").await;
    let moved = problem_after_the_answer(
        "HTTP/1.1 301 Moved Permanently\r\nLocation: https://voron.example/\r\n\r\n",
    )
    .await;

    assert!(matches!(page, LinkError::NotAPrintersServer(_)));
    assert!(matches!(missing, LinkError::NotAPrintersServer(_)));
    assert!(matches!(something_else, LinkError::NotAPrintersServer(_)));
    assert!(matches!(locked, LinkError::Unauthorised(_)));
    assert!(matches!(hollow, LinkError::NothingBehindProxy(_)));
    assert!(matches!(full, LinkError::TurnedDown { status: 503, .. }));
    assert!(
        matches!(moved, LinkError::Redirected { location, .. } if location == "https://voron.example/")
    );
}
