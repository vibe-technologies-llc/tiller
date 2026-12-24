use std::{collections::HashMap, future::pending, net::SocketAddr, sync::Arc, time::Duration};

use parking_lot::Mutex;
use rcgen::generate_simple_self_signed;
use serde_json::Value;
use tiller_server::{Host, WayOut};
use tokio::{
    io::{AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _},
    net::TcpListener,
    sync::watch,
    time::{sleep, timeout},
};
use tokio_rustls::{
    TlsAcceptor,
    rustls::{
        RootCertStore, ServerConfig,
        crypto::{CryptoProvider, ring},
        pki_types::PrivateKeyDer,
    },
};

use crate::files::printer::{PATIENCE, no_computer};

pub const HOSTS: [&str; 7] = [
    "ntfy.sh",
    "ntfy.example",
    "hook.example",
    "discord.com",
    "api.telegram.org",
    "matrix.example",
    "apprise.example",
];
pub const CAMERA: &str = "camera.example";

const LONG_ENOUGH_FOR_ANOTHER: Duration = Duration::from_millis(300);

#[derive(Clone, Debug)]
pub struct Letter {
    pub host: String,
    pub line: String,
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,
}

impl Letter {
    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap()
    }

    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    pub fn header(&self, name: &str) -> &str {
        self.headers.get(name).map_or("", String::as_str)
    }
}

#[derive(Clone, Debug)]
pub enum Answer {
    Silence,
    Says {
        status: &'static str,
        headers: String,
        body: Vec<u8>,
    },
}

impl Answer {
    pub fn says(status: &'static str, body: impl Into<Vec<u8>>) -> Self {
        Self::Says {
            status,
            headers: String::new(),
            body: body.into(),
        }
    }

    pub fn leads_to(address: &str) -> Self {
        Self::Says {
            status: "307 Temporary Redirect",
            headers: format!("location: {address}\r\n"),
            body: Vec::new(),
        }
    }
}

struct Shared {
    answers: Mutex<HashMap<String, Answer>>,
    letters: watch::Sender<Vec<Letter>>,
}

pub struct Pretend {
    encrypted: SocketAddr,
    pub plain: SocketAddr,
    authorities: Arc<RootCertStore>,
    shared: Arc<Shared>,
}

impl Pretend {
    pub async fn start() -> Self {
        let shown = generate_simple_self_signed(
            HOSTS
                .into_iter()
                .chain([CAMERA])
                .map(str::to_owned)
                .collect::<Vec<_>>(),
        )
        .unwrap();
        let private = PrivateKeyDer::Pkcs8(shown.signing_key.serialize_der().into());
        let mut authorities = RootCertStore::empty();

        authorities.add(shown.cert.der().clone()).unwrap();

        let config = ServerConfig::builder_with_provider(provider())
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(vec![shown.cert.der().clone()], private)
            .unwrap();
        let acceptor = TlsAcceptor::from(Arc::new(config));

        let encrypted = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let plain = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let shared = Arc::new(Shared {
            answers: Mutex::default(),
            letters: watch::Sender::default(),
        });

        let pretend = Self {
            encrypted: encrypted.local_addr().unwrap(),
            plain: plain.local_addr().unwrap(),
            authorities: Arc::new(authorities),
            shared: shared.clone(),
        };

        let of_the_encrypted = shared.clone();

        tokio::spawn(async move {
            while let Ok((stream, _)) = encrypted.accept().await {
                let (acceptor, shared) = (acceptor.clone(), of_the_encrypted.clone());

                tokio::spawn(async move {
                    if let Ok(stream) = acceptor.accept(stream).await {
                        answer(stream, shared).await;
                    }
                });
            }
        });
        tokio::spawn(async move {
            while let Ok((stream, _)) = plain.accept().await {
                tokio::spawn(answer(stream, shared.clone()));
            }
        });

        pretend
    }

    pub fn host(&self) -> Host {
        no_computer().with_way_out(WayOut::Only {
            address: self.encrypted,
            authorities: self.authorities.clone(),
        })
    }

    pub fn with_a_certificate_nobody_vouches_for(&self) -> Host {
        no_computer().with_way_out(WayOut::Only {
            address: self.encrypted,
            authorities: Arc::new(RootCertStore::empty()),
        })
    }

    pub fn answers(&self, host: &str, answer: Answer) {
        self.shared.answers.lock().insert(host.to_owned(), answer);
    }

    pub fn letters_to(&self, host: &str) -> Vec<Letter> {
        self.shared
            .letters
            .borrow()
            .iter()
            .filter(|letter| letter.host == host)
            .cloned()
            .collect()
    }

    pub async fn gets(&self, host: &str, count: usize) -> Vec<Letter> {
        let mut letters = self.shared.letters.subscribe();
        let to_the_host = |letters: &Vec<Letter>| {
            letters.iter().filter(|letter| letter.host == host).count() >= count
        };

        timeout(PATIENCE, letters.wait_for(to_the_host))
            .await
            .unwrap_or_else(|_| panic!("{host} got {:?}", self.letters_to(host)))
            .unwrap();

        self.letters_to(host)
    }

    pub async fn gets_only(&self, host: &str, count: usize) -> Vec<Letter> {
        let [letters] = self.each_gets_only([(host, count)]).await;

        letters
    }

    pub async fn each_gets_only<const HOSTS: usize>(
        &self,
        expected: [(&str, usize); HOSTS],
    ) -> [Vec<Letter>; HOSTS] {
        for (host, count) in expected {
            self.gets(host, count).await;
        }

        sleep(LONG_ENOUGH_FOR_ANOTHER).await;

        expected.map(|(host, count)| {
            let letters = self.letters_to(host);

            assert_eq!(letters.len(), count, "{host}: {letters:?}");
            letters
        })
    }
}

async fn answer<S: AsyncRead + AsyncWrite + Unpin>(mut stream: S, shared: Arc<Shared>) {
    let mut head = Vec::new();

    while !head.ends_with(b"\r\n\r\n") {
        let Ok(byte) = stream.read_u8().await else {
            return;
        };

        head.push(byte);
    }

    let head = String::from_utf8(head).unwrap();
    let mut lines = head.lines();

    let line = lines.next().unwrap().to_owned();
    let headers = lines
        .filter_map(|line| line.split_once(": "))
        .map(|(name, value)| (name.to_lowercase(), value.to_owned()))
        .collect::<HashMap<_, _>>();

    let length = headers
        .get("content-length")
        .map_or(0, |length| length.parse().unwrap());
    let mut body = vec![0; length];

    stream.read_exact(&mut body).await.unwrap();

    let host = headers["host"].clone();
    let answer = shared.answers.lock().get(&host).cloned();

    shared.letters.send_modify(|letters| {
        letters.push(Letter {
            host,
            line,
            headers,
            body,
        });
    });

    match answer.unwrap_or_else(|| Answer::says("200 OK", "{}")) {
        Answer::Silence => pending().await,

        Answer::Says {
            status,
            headers,
            body,
        } => {
            let head = format!(
                "HTTP/1.1 {status}\r\n{headers}content-length: {}\r\n\r\n",
                body.len()
            );

            stream.write_all(head.as_bytes()).await.unwrap();
            stream.write_all(&body).await.unwrap();
            stream.shutdown().await.unwrap();
        }
    }
}

#[expect(deprecated)]
fn provider() -> Arc<CryptoProvider> {
    Arc::new(ring::default_provider())
}
