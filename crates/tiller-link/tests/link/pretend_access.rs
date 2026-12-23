use std::{collections::HashMap, sync::Arc};

use base64::{Engine as _, prelude::BASE64_URL_SAFE_NO_PAD};
use form_urlencoded::parse;
use parking_lot::Mutex;
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use tiller_link::{Address, SignIn};
use tokio::{
    io::{AsyncReadExt as _, AsyncWriteExt as _},
    net::{TcpListener, TcpStream},
    sync::mpsc,
    task::JoinHandle,
    time::timeout,
};

use crate::pretend::{Client, PATIENCE, peek_the_head};

const CLIENT: &str = "client-1";

pub struct PretendAccess {
    pub port: u16,
    state: Arc<Mutex<State>>,
    let_through: mpsc::UnboundedReceiver<Client>,
    serving: JoinHandle<()>,
}

pub struct State {
    pub good_token: String,
    pub good_renewal: String,
    pub token_lasts: u64,
    pub answers_instead: Option<(u16, &'static str)>,
    pub renewals: usize,
    pub tokens_seen: Vec<String>,
    tokens_given: usize,
    codes: HashMap<String, Value>,
}

impl Drop for PretendAccess {
    fn drop(&mut self) {
        self.serving.abort();
    }
}

impl PretendAccess {
    pub async fn start() -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let (sends_on, let_through) = mpsc::unbounded_channel();
        let state = Arc::new(Mutex::new(State {
            good_token: String::new(),
            good_renewal: String::new(),
            token_lasts: 900,
            answers_instead: None,
            renewals: 0,
            tokens_seen: Vec::new(),
            tokens_given: 0,
            codes: HashMap::new(),
        }));

        let serving = tokio::spawn({
            let state = Arc::clone(&state);

            async move {
                while let Ok((stream, _)) = listener.accept().await {
                    tokio::spawn(serve(stream, port, Arc::clone(&state), sends_on.clone()));
                }
            }
        });

        Self {
            port,
            state,
            let_through,
            serving,
        }
    }

    pub fn address(&self) -> Address {
        format!("http://127.0.0.1:{}", self.port).parse().unwrap()
    }

    pub fn set<T>(&self, change: impl FnOnce(&mut State) -> T) -> T {
        change(&mut self.state.lock())
    }

    pub async fn accept(&mut self) -> Client {
        timeout(PATIENCE, self.let_through.recv())
            .await
            .unwrap()
            .unwrap()
    }

    pub async fn accept_and_open(&mut self) -> Client {
        let mut client = self.accept().await;

        client.answer_until("server.gcode_store").await;
        client
    }

    pub fn somebody_signs_in(&self, page: &str) -> String {
        let (_, query) = page.split_once('?').unwrap();
        let asked: HashMap<_, _> = parse(query.as_bytes()).into_owned().collect();
        let code = format!("code-{}", self.state.lock().codes.len());
        let back = format!(
            "{}?code={code}&state={}",
            asked["redirect_uri"], asked["state"]
        );

        assert_eq!(asked["client_id"], CLIENT);
        assert_eq!(asked["code_challenge_method"], "S256");
        assert_eq!(asked["resource"], self.address().origin());

        self.state.lock().codes.insert(code, json!(asked));
        back
    }

    pub fn sign_in(&self) -> SignIn {
        SignIn::start(self.address(), SignIn::LASTS).unwrap()
    }
}

impl State {
    fn grant(&mut self) -> (u16, String) {
        self.tokens_given += 1;
        self.good_token = format!("oauth:token-{}", self.tokens_given);
        self.good_renewal = format!("renewal-{}", self.tokens_given);

        let granted = json!({
            "access_token": self.good_token,
            "token_type": "bearer",
            "expires_in": self.token_lasts,
            "refresh_token": self.good_renewal,
        });

        (200, granted.to_string())
    }

    fn exchange(&mut self, form: &HashMap<String, String>) -> (u16, String) {
        let refused = (400, json!({"error": "invalid_grant"}).to_string());

        if form["grant_type"] == "refresh_token" {
            self.renewals += 1;

            return if form["refresh_token"] == self.good_renewal {
                self.grant()
            } else {
                refused
            };
        }

        let Some(asked) = self.codes.remove(&form["code"]) else {
            return refused;
        };
        let challenge = BASE64_URL_SAFE_NO_PAD.encode(Sha256::digest(&form["code_verifier"]));

        if asked["code_challenge"] == challenge && asked["redirect_uri"] == form["redirect_uri"] {
            self.grant()
        } else {
            refused
        }
    }
}

async fn serve(
    mut stream: TcpStream,
    port: u16,
    state: Arc<Mutex<State>>,
    sends_on: mpsc::UnboundedSender<Client>,
) {
    let head = peek_the_head(&stream).await;
    let path = head.split(' ').nth(1).unwrap_or_default();

    let (status, body) = match path {
        "/.well-known/oauth-authorization-server" => (200, description(port)),
        "/register" => (201, json!({"client_id": CLIENT}).to_string()),

        "/token" => {
            let form = parse(posted(&mut stream, &head).await.as_bytes())
                .into_owned()
                .collect();

            state.lock().exchange(&form)
        }

        _ => {
            let shown = head
                .lines()
                .find_map(|line| line.strip_prefix("authorization: Bearer "))
                .or_else(|| {
                    head.lines()
                        .find_map(|line| line.strip_prefix("Authorization: Bearer "))
                })
                .unwrap_or_default()
                .to_owned();
            let refusal = {
                let mut state = state.lock();

                let is_good = !shown.is_empty() && shown == state.good_token;

                state.tokens_seen.push(shown);

                match state.answers_instead {
                    Some((status, body)) => Some((status, body.to_owned())),
                    None if is_good => None,
                    None => Some((401, String::new())),
                }
            };

            let Some(refusal) = refusal else {
                let _the_test_is_over = sends_on.send(Client::welcome(stream).await);

                return;
            };

            refusal
        }
    };

    let answer = format!(
        "HTTP/1.1 {status} Pretend\r\nCF-RAY: pretend\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let mut unread = [0; 16 * 1024];

    let _what_was_peeked = stream.try_read(&mut unread);
    let _they_may_have_left = stream.write_all(answer.as_bytes()).await;
}

fn description(port: u16) -> String {
    let at = |path: &str| format!("http://127.0.0.1:{port}{path}");

    json!({
        "issuer": at(""),
        "authorization_endpoint": at("/authorize"),
        "token_endpoint": at("/token"),
        "registration_endpoint": at("/register"),
    })
    .to_string()
}

async fn posted(stream: &mut TcpStream, head: &str) -> String {
    let (head, _) = head.split_once("\r\n\r\n").unwrap();
    let length: usize = head
        .lines()
        .find_map(|line| line.strip_prefix("Content-Length: "))
        .unwrap()
        .parse()
        .unwrap();

    let mut whole = vec![0; head.len() + 4 + length];

    stream.read_exact(&mut whole).await.unwrap();
    String::from_utf8(whole.split_off(head.len() + 4)).unwrap()
}
