use std::{
    io::{Read as _, Write as _},
    net::TcpStream as BlockingStream,
    sync::Arc,
    time::Duration,
};

use parking_lot::Mutex;
use serde_json::{Value, json};
use tiller_link::Address;
use tokio::{
    io::{AsyncReadExt as _, AsyncWriteExt as _, copy_bidirectional},
    net::{TcpListener, TcpStream},
    runtime::{Builder, Runtime},
    time::sleep,
};

use super::server::Server;

const UNTIL_THE_PORT_IS_FREE: Duration = Duration::from_secs(5);
const LARGEST_HEAD: usize = 16 * 1024;

pub struct Road {
    port: u16,
    leads_to: u16,
    guard: Option<Arc<Mutex<Guard>>>,
    running: Option<Runtime>,
}

pub struct Guard {
    pub token: String,
    pub renewal: String,
    pub token_lasts: u64,
    pub tokens_shown: Vec<String>,
    given: usize,
}

impl Road {
    pub fn at_home(server: &Server) -> Self {
        Self::to(server, None)
    }

    pub fn through_cloudflare(server: &Server) -> Self {
        Self::to(
            server,
            Some(Arc::new(Mutex::new(Guard {
                token: String::new(),
                renewal: String::new(),
                token_lasts: 900,
                tokens_shown: Vec::new(),
                given: 0,
            }))),
        )
    }

    fn to(server: &Server, guard: Option<Arc<Mutex<Guard>>>) -> Self {
        let mut road = Self {
            port: 0,
            leads_to: server.address().port(),
            guard,
            running: None,
        };

        road.come_back();
        road
    }

    pub fn address(&self) -> Address {
        format!("127.0.0.1:{}", self.port).parse().unwrap()
    }

    pub fn guard<T>(&self, look: impl FnOnce(&mut Guard) -> T) -> T {
        look(&mut self.guard.as_ref().unwrap().lock())
    }

    pub fn go_away(&mut self) {
        if let Some(running) = self.running.take() {
            running.shutdown_timeout(UNTIL_THE_PORT_IS_FREE);
        }
    }

    pub fn come_back(&mut self) {
        let runtime = Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .unwrap();
        let listener = runtime
            .block_on(TcpListener::bind(("127.0.0.1", self.port)))
            .unwrap();
        let (leads_to, guard) = (self.leads_to, self.guard.clone());

        self.port = listener.local_addr().unwrap().port();

        let port = self.port;

        runtime.spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(lead(stream, port, leads_to, guard.clone()));
            }
        });
        self.running = Some(runtime);
    }

    pub fn somebody_signs_in(page: &str) {
        let (_, query) = page.split_once('?').unwrap();
        let said = |name: &str| {
            form_urlencoded::parse(query.as_bytes())
                .find(|(key, _)| key == name)
                .unwrap()
                .1
                .into_owned()
        };
        let back = said("redirect_uri");
        let named = back.strip_prefix("http://").unwrap();
        let (authority, path) = named.split_at(named.find('/').unwrap());

        let answer = opened(
            authority,
            &format!("{path}?code=code&state={}", said("state")),
        );
        let thanks = opened(authority, "/thanks");

        assert!(answer.starts_with("HTTP/1.1 303"), "{answer}");
        assert!(thanks.starts_with("HTTP/1.1 200"), "{thanks}");
    }
}

fn opened(authority: &str, target: &str) -> String {
    let mut browser = BlockingStream::connect(authority).unwrap();
    let mut answer = String::new();

    write!(
        browser,
        "GET {target} HTTP/1.1\r\nHost: {authority}\r\n\r\n"
    )
    .unwrap();
    browser.read_to_string(&mut answer).unwrap();
    answer
}

impl Drop for Road {
    fn drop(&mut self) {
        self.go_away();
    }
}

impl Guard {
    fn grant(&mut self) -> Value {
        self.given += 1;
        self.token = format!("oauth:token-{}", self.given);
        self.renewal = format!("renewal-{}", self.given);

        json!({
            "access_token": self.token,
            "token_type": "Bearer",
            "expires_in": self.token_lasts,
            "refresh_token": self.renewal,
        })
    }

    fn answer(&mut self, head: &str, port: u16) -> Option<(u16, Value)> {
        let at = |path: &str| format!("http://127.0.0.1:{port}{path}");

        match head.split(' ').nth(1).unwrap_or_default() {
            "/.well-known/oauth-authorization-server" => Some((
                200,
                json!({
                    "issuer": at(""),
                    "authorization_endpoint": at("/authorize"),
                    "token_endpoint": at("/token"),
                    "registration_endpoint": at("/register"),
                }),
            )),

            "/register" => Some((201, json!({"client_id": "client"}))),

            "/token" if head.contains("grant_type=refresh_token") => {
                let is_right = !self.renewal.is_empty()
                    && head.contains(&format!("refresh_token={}&", self.renewal));

                Some(if is_right {
                    (200, self.grant())
                } else {
                    (400, json!({"error": "invalid_grant"}))
                })
            }

            "/token" => Some((200, self.grant())),

            _ => {
                let shown = head
                    .lines()
                    .filter_map(|line| line.split_once(": "))
                    .find(|(name, _)| name.eq_ignore_ascii_case("authorization"))
                    .map_or("", |(_, value)| value.trim_start_matches("Bearer "));
                let is_let_in = !shown.is_empty() && shown == self.token;

                self.tokens_shown.push(shown.to_owned());
                (!is_let_in).then_some((401, json!({})))
            }
        }
    }
}

async fn lead(mut stream: TcpStream, port: u16, leads_to: u16, guard: Option<Arc<Mutex<Guard>>>) {
    if let Some(guard) = guard {
        let asked = peek(&stream).await;
        let refused = guard.lock().answer(&asked, port);

        if let Some((status, answer)) = refused {
            let answer = answer.to_string();
            let written = format!(
                "HTTP/1.1 {status} Pretend\r\nCF-RAY: pretend\r\nContent-Length: {}\r\n\r\n{answer}",
                answer.len()
            );

            let _what_was_peeked = stream.read(&mut vec![0; LARGEST_HEAD]).await;
            let _the_app_may_be_gone = stream.write_all(written.as_bytes()).await;

            return;
        }
    }

    if let Ok(mut there) = TcpStream::connect(("127.0.0.1", leads_to)).await {
        let _either_may_leave = copy_bidirectional(&mut stream, &mut there).await;
    }
}

async fn peek(stream: &TcpStream) -> String {
    let mut seen = vec![0; LARGEST_HEAD];

    loop {
        let read = stream.peek(&mut seen).await.unwrap_or_default();
        let head = String::from_utf8_lossy(&seen[..read]).into_owned();
        let is_whole = head.split_once("\r\n\r\n").is_some_and(|(head, body)| {
            let length = head
                .lines()
                .find_map(|line| line.strip_prefix("Content-Length: "))
                .map_or(0, |length| length.parse().unwrap());

            body.len() >= length
        });

        if read == 0 || is_whole {
            return head;
        }

        sleep(Duration::from_millis(1)).await;
    }
}
