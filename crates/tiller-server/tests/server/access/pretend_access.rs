use std::{
    net::SocketAddr,
    sync::Arc,
    time::{Duration, SystemTime},
};

use base64::{Engine as _, prelude::BASE64_URL_SAFE_NO_PAD};
use parking_lot::Mutex;
use rcgen::generate_simple_self_signed;
use rsa::{
    BoxedUint,
    pkcs1v15::SigningKey,
    signature::{SignatureEncoding as _, Signer as _},
    traits::PublicKeyParts as _,
};
use serde_json::{Value, json};
use sha2::Sha256;
use tiller_config::{CloudflareSection, Config};
use tiller_machine::Machine;
use tiller_server::{Host, WayOut};
use tokio::{
    io::{AsyncReadExt as _, AsyncWriteExt as _},
    net::{TcpListener, TcpStream},
    sync::watch,
};
use tokio_rustls::{
    TlsAcceptor,
    rustls::{
        RootCertStore, ServerConfig,
        crypto::{CryptoProvider, ring},
        pki_types::PrivateKeyDer,
    },
};

use crate::access::primes::another_key;

pub const DOOR: &str = "printer.example.com";
pub const TEAM: &str = "https://workshop.cloudflareaccess.com";
pub const AUDIENCE: &str = "32eafc7626e974616deaf0dc3ce63d7bcbed58a2731e84d06bc3cdf1b53c4228";
pub const SOMEBODY: &str = "ada@example.com";

const TEAMS_HOST: &str = "workshop.cloudflareaccess.com";
const ASSERTION: &str = "cf-access-jwt-assertion";

pub struct TeamKey {
    pub id: String,
    signing: SigningKey<Sha256>,
}

impl TeamKey {
    pub fn make(id: &str) -> Self {
        Self {
            id: id.to_owned(),
            signing: SigningKey::new(another_key()),
        }
    }

    pub fn modulus(&self) -> Vec<u8> {
        self.signing
            .as_ref()
            .n()
            .to_be_bytes_trimmed_vartime()
            .into()
    }

    fn published(&self) -> Value {
        let exponent: &BoxedUint = self.signing.as_ref().e();

        json!({
            "kid": self.id,
            "kty": "RSA",
            "alg": "RS256",
            "use": "sig",
            "n": BASE64_URL_SAFE_NO_PAD.encode(self.modulus()),
            "e": BASE64_URL_SAFE_NO_PAD.encode(exponent.to_be_bytes_trimmed_vartime()),
        })
    }

    pub fn sign(&self, header: &Value, claims: &Value) -> String {
        let signed = unsigned(header, claims);
        let signature = self.signing.sign(signed.as_bytes()).to_bytes();

        format!("{signed}.{}", BASE64_URL_SAFE_NO_PAD.encode(signature))
    }

    pub fn header(&self) -> Value {
        json!({"alg": "RS256", "kid": self.id, "typ": "JWT"})
    }

    pub fn vouches(&self) -> String {
        self.vouches_for(Duration::from_hours(24))
    }

    pub fn vouches_for(&self, time: Duration) -> String {
        self.sign(&self.header(), &claims(time))
    }
}

pub fn unsigned(header: &Value, claims: &Value) -> String {
    [header, claims]
        .map(|part| BASE64_URL_SAFE_NO_PAD.encode(part.to_string()))
        .join(".")
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

pub fn claims(time: Duration) -> Value {
    json!({
        "aud": [AUDIENCE],
        "email": SOMEBODY,
        "exp": now() + time.as_secs(),
        "iat": now(),
        "nbf": now(),
        "iss": TEAM,
        "type": "app",
        "identity_nonce": "6ei69kawdKzMIAPF",
        "sub": "7335d417-61da-459d-899c-0a01c76a2f94",
        "country": "US",
    })
}

pub fn through_the_tunnel(assertion: &str) -> Vec<(&'static str, &str)> {
    let mut headers = without_access(DOOR);

    headers.push((ASSERTION, assertion));
    headers
}

pub fn without_access(host: &'static str) -> Vec<(&'static str, &'static str)> {
    vec![
        ("host", host),
        ("cdn-loop", "cloudflare; loops=1"),
        ("cf-connecting-ip", "203.0.113.7"),
        ("cf-ray", "230b030023ae2822-SJC"),
        ("x-forwarded-for", "203.0.113.7"),
        ("x-forwarded-proto", "https"),
    ]
}

pub fn door_to_cloudflare() -> Config {
    let written = |text: &str| text.to_owned();

    Config {
        cloudflare: Some(CloudflareSection {
            team: written("workshop").try_into().unwrap(),
            audience: written(AUDIENCE).try_into().unwrap(),
            host: written(DOOR).try_into().unwrap(),
        }),
        ..Config::default()
    }
}

struct Shared {
    published: Mutex<Vec<Value>>,
    is_silent: bool,
    asked: watch::Sender<usize>,
}

pub struct PretendAccess {
    address: SocketAddr,
    authorities: Arc<RootCertStore>,
    shared: Arc<Shared>,
}

impl PretendAccess {
    pub async fn with_keys(keys: &[&TeamKey]) -> Self {
        Self::start(keys, false).await
    }

    pub async fn that_never_answers() -> Self {
        Self::start(&[], true).await
    }

    async fn start(keys: &[&TeamKey], is_silent: bool) -> Self {
        let shown = generate_simple_self_signed([TEAMS_HOST.to_owned()]).unwrap();
        let private = PrivateKeyDer::Pkcs8(shown.signing_key.serialize_der().into());

        let config = ServerConfig::builder_with_provider(provider())
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(vec![shown.cert.der().clone()], private)
            .unwrap();
        let acceptor = TlsAcceptor::from(Arc::new(config));

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let shared = Arc::new(Shared {
            published: Mutex::default(),
            is_silent,
            asked: watch::Sender::default(),
        });
        let mut authorities = RootCertStore::empty();

        authorities.add(shown.cert.der().clone()).unwrap();
        tokio::spawn(answer_everybody(listener, acceptor, shared.clone()));

        let access = Self {
            address,
            authorities: Arc::new(authorities),
            shared,
        };

        access.publish(keys);
        access
    }

    pub fn publish(&self, keys: &[&TeamKey]) {
        *self.shared.published.lock() = keys.iter().map(|key| key.published()).collect();
    }

    pub fn times_asked(&self) -> usize {
        *self.shared.asked.borrow()
    }

    pub async fn is_asked(&self) {
        let mut asked = self.shared.asked.subscribe();

        asked.wait_for(|times| *times > 0).await.unwrap();
    }

    pub fn reached_from(&self) -> Host {
        Host::new(Machine::absent()).with_way_out(WayOut::Only {
            address: self.address,
            authorities: self.authorities.clone(),
        })
    }

    pub fn shown_another_certificate(&self) -> Host {
        Host::new(Machine::absent()).with_way_out(WayOut::Only {
            address: self.address,
            authorities: Arc::new(RootCertStore::empty()),
        })
    }
}

async fn answer_everybody(listener: TcpListener, acceptor: TlsAcceptor, shared: Arc<Shared>) {
    while let Ok((stream, _)) = listener.accept().await {
        tokio::spawn(answer(stream, acceptor.clone(), shared.clone()));
    }
}

async fn answer(stream: TcpStream, acceptor: TlsAcceptor, shared: Arc<Shared>) {
    let Ok(mut stream) = acceptor.accept(stream).await else {
        return;
    };
    let mut asked = Vec::new();

    while !asked.ends_with(b"\r\n\r\n") {
        asked.push(stream.read_u8().await.unwrap());
    }

    let asked = String::from_utf8(asked).unwrap().to_lowercase();

    assert!(asked.starts_with("get /cdn-cgi/access/certs http/1.1\r\n"));
    assert!(asked.contains(&format!("\r\nhost: {TEAMS_HOST}\r\n")));

    shared.asked.send_modify(|times| *times += 1);

    if shared.is_silent {
        std::future::pending::<()>().await;
    }

    let body = json!({"keys": *shared.published.lock(), "public_certs": []}).to_string();
    let (first, second) = body.split_at(body.len() / 2);

    let answer = format!(
        "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ntransfer-encoding: chunked\r\n\r\n\
         {:x}\r\n{first}\r\n{:x}\r\n{second}\r\n0\r\n\r\n",
        first.len(),
        second.len(),
    );

    stream.write_all(answer.as_bytes()).await.unwrap();
    stream.shutdown().await.unwrap();
}

#[expect(deprecated)]
fn provider() -> Arc<CryptoProvider> {
    Arc::new(ring::default_provider())
}
