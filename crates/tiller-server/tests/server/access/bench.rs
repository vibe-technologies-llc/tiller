use std::{collections::VecDeque, fs, net::SocketAddr, path::PathBuf, time::Duration};

use futures_util::{SinkExt as _, StreamExt as _};
use serde_json::{Value, json};
use tempfile::TempDir;
use tiller_config::Config;
use tiller_machine::Machine;
use tiller_protocol::KlippyState;
use tiller_server::{App, Host, Limits, Registry, serve};
use tiller_sim::{Arrival, Simulator};
use tiller_store::{Bounds, Store};
use tokio::{
    io::{AsyncReadExt as _, AsyncWriteExt as _},
    net::{TcpListener, TcpStream},
    time::timeout,
};
use tokio_tungstenite::{
    WebSocketStream, client_async,
    tungstenite::{Error, Message, client::IntoClientRequest as _},
};

pub const PATIENCE: Duration = Duration::from_secs(20);

pub const KEY: &str = "e514851f37b94c779d955212b6906f95";
pub const PASSWORD: &str = "my_password";
pub const STOP: &str = "printer.emergency_stop";

pub type Answer = Result<Value, (i64, String)>;

pub struct Printer {
    pub app: App,
    pub klipper: Simulator,
    pub address: SocketAddr,
    home: TempDir,
}

impl Printer {
    pub async fn among_strangers() -> Self {
        Self::start(nobody_trusted(), Limits::default()).await
    }

    pub async fn at_home() -> Self {
        Self::start(Config::default(), Limits::default()).await
    }

    pub async fn start(config: Config, limits: Limits) -> Self {
        Self::start_on(Host::new(Machine::absent()), config, limits).await
    }

    pub async fn start_on(host: Host, mut config: Config, limits: Limits) -> Self {
        let home = tempfile::tempdir().unwrap();
        let data = home.path().join("data");
        let gcodes = data.join("gcodes");
        let socket = home.path().join("klippy.sock");

        fs::create_dir_all(&gcodes).unwrap();
        Store::open(&data, Bounds::default())
            .unwrap()
            .put_api_key(KEY)
            .unwrap();

        config.files.data = Some(data);
        config.files.klipper = Some(home.path().join("klipper"));
        config.klippy.socket = Some(socket.clone());

        let klipper = Simulator::start(socket, gcodes, Arrival::Ready).unwrap();
        let app = App::assemble_on(host, config, Registry::default(), limits).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();

        tokio::spawn(serve(app.clone(), listener, std::future::pending()));

        let printer = Self {
            app,
            klipper,
            address,
            home,
        };

        printer.reaches(KlippyState::Ready).await;
        printer
    }

    pub async fn reaches(&self, state: KlippyState) {
        let mut snapshots = self.app.firmware().watch();

        timeout(
            PATIENCE,
            snapshots.wait_for(|snapshot| snapshot.state == state),
        )
        .await
        .unwrap()
        .unwrap();
    }

    pub async fn is_stopped(&self) {
        self.klipper.advance(Duration::from_secs(1)).unwrap();
        self.reaches(KlippyState::Shutdown).await;
    }

    pub fn at(&self, path: &str) -> PathBuf {
        self.home.path().join("data").join(path)
    }

    pub async fn send(&self, line: &str, headers: &[(&str, &str)], body: &str) -> (u16, Value) {
        let mut request = format!(
            "{line} HTTP/1.1\r\nconnection: close\r\ncontent-length: {}\r\n",
            body.len()
        );

        if !headers.iter().any(|(name, _)| *name == "host") {
            request.extend(["host: ", &self.address.to_string(), "\r\n"]);
        }

        if !headers.iter().any(|(name, _)| *name == "content-type") {
            request.push_str("content-type: application/json\r\n");
        }

        for (name, value) in headers {
            request.extend([name, ": ", value, "\r\n"]);
        }

        request.push_str("\r\n");
        request.push_str(body);

        let mut stream = TcpStream::connect(self.address).await.unwrap();
        let mut answer = String::new();

        stream.write_all(request.as_bytes()).await.unwrap();
        timeout(PATIENCE, stream.read_to_string(&mut answer))
            .await
            .unwrap()
            .unwrap();

        let (head, body) = answer.split_once("\r\n\r\n").unwrap();
        let status = head.split(' ').nth(1).unwrap().parse().unwrap();

        (
            status,
            serde_json::from_str(body).unwrap_or_else(|_| json!(body)),
        )
    }

    pub async fn ask(&self, line: &str, headers: &[(&str, &str)], body: Value) -> (u16, Value) {
        self.send(line, headers, &body.to_string()).await
    }

    pub async fn with_key(&self, line: &str, body: Value) -> Value {
        let (status, mut answer) = self.ask(line, &[("x-api-key", KEY)], body).await;

        assert_eq!(status, 200, "{line} {answer}");

        answer["result"].take()
    }

    pub async fn with_token(&self, line: &str, token: &str) -> (u16, Value) {
        let bearer = format!("Bearer {token}");

        self.ask(line, &[("authorization", &bearer)], json!({}))
            .await
    }

    pub async fn create(&self, name: &str) -> Session {
        let made = self
            .with_key(
                "POST /access/user",
                json!({"username": name, "password": PASSWORD}),
            )
            .await;

        Session::from(&made)
    }

    pub async fn one_shot_token(&self) -> String {
        let token = self.with_key("GET /access/oneshot_token", json!({})).await;

        token.as_str().unwrap().to_owned()
    }

    pub async fn connect(&self) -> Client {
        self.connect_to("/websocket", &[]).await.unwrap()
    }

    pub async fn connect_to(&self, path: &str, headers: &[(&str, &str)]) -> Result<Client, u16> {
        let mut request = format!("ws://{}{path}", self.address)
            .into_client_request()
            .unwrap();

        for (name, value) in headers {
            request.headers_mut().insert(
                tokio_tungstenite::tungstenite::http::HeaderName::try_from(*name).unwrap(),
                value.parse().unwrap(),
            );
        }

        let stream = TcpStream::connect(self.address).await.unwrap();

        match client_async(request, stream).await {
            Ok((socket, _)) => Ok(Client {
                socket,
                last_id: 0,
                heard: VecDeque::new(),
            }),

            Err(Error::Http(refused)) => Err(refused.status().as_u16()),
            Err(other) => panic!("a refusal was expected, not {other}"),
        }
    }
}

pub fn nobody_trusted() -> Config {
    let mut config = Config::default();

    config.access.trusted_networks.clear();
    config
}

pub struct Session {
    pub token: String,
    pub refresh_token: String,
}

impl From<&Value> for Session {
    fn from(answer: &Value) -> Self {
        let text = |field: &str| answer[field].as_str().unwrap().to_owned();

        Self {
            token: text("token"),
            refresh_token: text("refresh_token"),
        }
    }
}

pub struct Client {
    socket: WebSocketStream<TcpStream>,
    last_id: u64,
    heard: VecDeque<Value>,
}

impl Client {
    pub async fn next_frame(&mut self) -> Option<Message> {
        loop {
            match timeout(PATIENCE, self.socket.next()).await.unwrap() {
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                Some(Ok(message)) => return Some(message),
                Some(Err(_)) | None => return None,
            }
        }
    }

    async fn receive(&mut self) -> Value {
        match self.next_frame().await {
            Some(Message::Text(text)) => serde_json::from_str(&text).unwrap(),
            other => panic!("a text frame was expected, not {other:?}"),
        }
    }

    pub async fn call(&mut self, method: &str, params: Value) -> u64 {
        self.last_id += 1;

        let id = self.last_id;
        let call = json!({"jsonrpc": "2.0", "method": method, "params": params, "id": id});

        self.socket
            .send(Message::text(call.to_string()))
            .await
            .unwrap();
        id
    }

    pub async fn ask(&mut self, method: &str, params: Value) -> Answer {
        let id = self.call(method, params).await;

        loop {
            let mut message = self.receive().await;

            if message["id"] != id {
                self.heard.push_back(message);
                continue;
            }

            return if message["error"].is_null() {
                Ok(message["result"].take())
            } else {
                Err((
                    message["error"]["code"].as_i64().unwrap(),
                    message["error"]["message"].as_str().unwrap().to_owned(),
                ))
            };
        }
    }

    pub async fn hears(&mut self, method: &str) -> Value {
        loop {
            let mut message = match self.heard.pop_front() {
                Some(message) => message,
                None => self.receive().await,
            };

            if message["method"] == method {
                return message["params"].take();
            }
        }
    }

    pub async fn heard_so_far(&mut self) -> Vec<Value> {
        self.ask("access.info", json!({})).await.unwrap();

        self.heard
            .drain(..)
            .map(|mut message| message["method"].take())
            .collect()
    }
}

pub fn unauthorized() -> Answer {
    Err((-32602, "Unauthorized".to_owned()))
}
