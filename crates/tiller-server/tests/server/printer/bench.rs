use std::{
    collections::VecDeque, fs, future::pending, net::SocketAddr, path::PathBuf, time::Duration,
};

use futures_util::{SinkExt as _, StreamExt as _};
use serde_json::{Value, json};
use tempfile::TempDir;
use tiller_config::Config;
use tiller_firmware::Snapshot;
use tiller_machine::Machine;
use tiller_protocol::{
    KlippyState, StatusTree,
    objects::{JobState, PRINT_STATS, PrintStats},
};
use tiller_server::{App, Host, Limits, Registry, serve};
use tiller_sim::{Arrival, Simulator};
use tiller_store::{Bounds, Store};
use tokio::{
    io::{AsyncReadExt as _, AsyncWriteExt as _},
    net::{TcpListener, TcpStream},
    task::JoinHandle,
    time::timeout,
};
use tokio_tungstenite::{WebSocketStream, client_async, tungstenite::Message};

pub const PATIENCE: Duration = Duration::from_secs(8);
pub const SUBSCRIBE: &str = "printer.objects.subscribe";
pub const SCRIPT: &str = "printer.gcode.script";

const STATUS_UPDATE: &str = "notify_status_update";
const LONGEST_WAIT: Duration = Duration::from_secs(600);

pub struct Bench {
    pub app: App,
    pub simulator: Simulator,
    pub address: SocketAddr,
    folder: TempDir,
    serving: JoinHandle<()>,
}

impl Drop for Bench {
    fn drop(&mut self) {
        self.serving.abort();
    }
}

impl Bench {
    pub async fn ready() -> Self {
        let bench = Self::start(Arrival::Ready, Limits::default()).await;

        bench.reaches(KlippyState::Ready).await;
        bench
    }

    pub async fn start_configured(
        configure: impl FnOnce(&mut Config),
        arrival: Arrival,
        limits: Limits,
    ) -> Self {
        let folder = tempfile::tempdir().unwrap();

        Self::start_in(folder, no_computer(), configure, arrival, limits).await
    }

    pub async fn include_macros(&self, config: &str) {
        self.simulator.include(config).unwrap();
        self.simulator.vanish().unwrap();
        self.reaches(KlippyState::Disconnected).await;
        self.simulator.come_back(Arrival::Ready).unwrap();
        self.reaches(KlippyState::Ready).await;
    }

    pub async fn start_with_store(fill: impl FnOnce(&Store)) -> Self {
        let folder = tempfile::tempdir().unwrap();

        fill(&Store::open(&folder.path().join("data"), Bounds::default()).unwrap());

        Self::start_in(
            folder,
            no_computer(),
            |_| {},
            Arrival::Ready,
            Limits::default(),
        )
        .await
    }

    pub async fn start(arrival: Arrival, limits: Limits) -> Self {
        Self::start_on(no_computer(), arrival, limits).await
    }

    pub async fn start_on(host: Host, arrival: Arrival, limits: Limits) -> Self {
        let folder = tempfile::tempdir().unwrap();

        Self::start_in(folder, host, |_| {}, arrival, limits).await
    }

    pub async fn start_in(
        folder: TempDir,
        host: Host,
        configure: impl FnOnce(&mut Config),
        arrival: Arrival,
        limits: Limits,
    ) -> Self {
        let socket = folder.path().join("klippy.sock");
        let gcodes = folder.path().join("data/gcodes");

        fs::create_dir_all(&gcodes).unwrap();

        let mut config = Config::default();

        config.files.data = Some(folder.path().join("data"));
        config.files.klipper = Some(folder.path().join("klipper"));
        config.klippy.socket = Some(socket.clone());
        configure(&mut config);

        let simulator = Simulator::start(socket, gcodes, arrival).unwrap();
        let app = App::assemble_on(host, config, Registry::default(), limits).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let served = app.clone();

        Self {
            app,
            simulator,
            address,
            folder,
            serving: tokio::spawn(async move {
                serve(served, listener, pending()).await.unwrap();
            }),
        }
    }

    pub fn write_gcode(&self, name: &str, gcode: &str) {
        let path = self.data("gcodes").join(name);

        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, gcode).unwrap();
    }

    pub fn write_long_print(&self, name: &str) {
        self.write_gcode(name, "G28\nG1 X200 F300\nG1 X0\nG1 X200\nG1 X0\n");
    }

    pub fn advance(&self, seconds: f64) {
        self.simulator
            .advance(Duration::from_secs_f64(seconds))
            .unwrap();
    }

    pub fn advance_until(&self, holds: impl Fn(&StatusTree) -> bool) {
        assert!(self.simulator.advance_until(LONGEST_WAIT, holds).unwrap());
    }

    pub async fn reaches(&self, state: KlippyState) {
        self.sees(&format!("{state:?}"), |snapshot| snapshot.state == state)
            .await;
    }

    pub async fn sees_job(&self, state: JobState) {
        self.sees(&format!("{state:?}"), |snapshot| {
            snapshot
                .status
                .raw(PRINT_STATS)
                .is_some_and(|job| job["state"] == json!(state))
        })
        .await;
    }

    pub async fn sees(&self, what: &str, holds: impl FnMut(&Snapshot) -> bool) {
        let mut snapshots = self.app.firmware().watch();

        let seen = timeout(PATIENCE, snapshots.wait_for(holds)).await.is_ok();

        assert!(seen, "the server never saw {what}");
    }

    pub async fn simulator_shows(&self, what: &str, holds: impl Fn(&Simulator) -> bool) {
        let shown = timeout(PATIENCE, self.simulator.until(holds)).await.is_ok();

        assert!(shown, "the simulator never showed {what}");
    }

    pub async fn come_back_from_restart(&self) {
        self.advance_until(StatusTree::is_empty);
        self.reaches(KlippyState::Disconnected).await;
        self.advance(1.0);
        self.reaches(KlippyState::Startup).await;
        self.advance(2.0);
        self.reaches(KlippyState::Ready).await;
    }

    pub async fn connect(&self) -> Client {
        self.connect_to("/websocket").await.unwrap()
    }

    pub async fn connect_to(&self, path: &str) -> Result<Client, u16> {
        Client::connect(self.address, path).await
    }

    pub async fn get(&self, target: &str) -> (u16, Value) {
        self.http("GET", target, "").await
    }

    pub fn data(&self, path: &str) -> PathBuf {
        self.folder.path().join("data").join(path)
    }

    pub async fn delete(&self, target: &str) -> (u16, Value) {
        self.http("DELETE", target, "").await
    }

    pub async fn post(&self, target: &str, body: &Value) -> (u16, Value) {
        self.http("POST", target, &body.to_string()).await
    }

    async fn http(&self, verb: &str, target: &str, body: &str) -> (u16, Value) {
        let request = format!(
            "{verb} {target} HTTP/1.1\r\nhost: {}\r\nconnection: close\r\n\
             content-type: application/json\r\ncontent-length: {}\r\n\r\n{body}",
            self.address,
            body.len()
        );

        let mut stream = TcpStream::connect(self.address).await.unwrap();
        let mut answer = String::new();

        stream.write_all(request.as_bytes()).await.unwrap();
        timeout(PATIENCE, stream.read_to_string(&mut answer))
            .await
            .unwrap()
            .unwrap();

        let (head, body) = answer.split_once("\r\n\r\n").unwrap();
        let status = head.split(' ').nth(1).unwrap().parse().unwrap();

        (status, serde_json::from_str(body).unwrap())
    }
}

pub struct Client {
    socket: WebSocketStream<TcpStream>,
    last_id: u64,
    heard: VecDeque<Value>,
}

impl Client {
    pub async fn connect(address: SocketAddr, path: &str) -> Result<Self, u16> {
        let stream = TcpStream::connect(address).await.unwrap();
        let connected = client_async(format!("ws://{address}{path}"), stream).await;

        match connected {
            Ok((socket, _)) => Ok(Self {
                socket,
                last_id: 0,
                heard: VecDeque::new(),
            }),

            Err(tokio_tungstenite::tungstenite::Error::Http(refused)) => {
                Err(refused.status().as_u16())
            }

            Err(other) => panic!("a refusal was expected, not {other}"),
        }
    }

    pub async fn send(&mut self, message: &Value) {
        self.socket
            .send(Message::text(message.to_string()))
            .await
            .unwrap();
    }

    pub async fn next_frame(&mut self) -> Option<Message> {
        loop {
            match timeout(PATIENCE, self.socket.next()).await.unwrap() {
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                Some(Ok(message)) => return Some(message),
                Some(Err(_)) | None => return None,
            }
        }
    }

    pub async fn receive(&mut self) -> Value {
        match self.next_frame().await {
            Some(Message::Text(text)) => serde_json::from_str(&text).unwrap(),
            other => panic!("a text frame was expected, not {other:?}"),
        }
    }

    pub async fn call(&mut self, method: &str, params: Value) -> u64 {
        self.last_id += 1;

        let id = self.last_id;

        self.send(&json!({"jsonrpc": "2.0", "method": method, "params": params, "id": id}))
            .await;
        id
    }

    pub async fn reply_to(&mut self, id: u64) -> Result<Value, (i64, String)> {
        let is_the_reply = |message: &Value| message["id"] == id && message["method"].is_null();

        let mut reply = match self.heard.iter().position(is_the_reply) {
            Some(index) => self.heard.remove(index).unwrap(),

            None => loop {
                let message = self.receive().await;

                if is_the_reply(&message) {
                    break message;
                }

                self.heard.push_back(message);
            },
        };

        if reply["error"].is_null() {
            return Ok(reply["result"].take());
        }

        Err((
            reply["error"]["code"].as_i64().unwrap(),
            reply["error"]["message"].as_str().unwrap().to_owned(),
        ))
    }

    pub async fn ask(&mut self, method: &str, params: Value) -> Result<Value, (i64, String)> {
        let id = self.call(method, params).await;

        self.reply_to(id).await
    }

    pub async fn call_until_klipper_has_it(&mut self, method: &str) -> u64 {
        let id = self.call(method, json!({})).await;

        self.ask(
            "printer.objects.query",
            json!({"objects": {"webhooks": null}}),
        )
        .await
        .unwrap();
        id
    }

    pub async fn run(&mut self, script: &str) -> Result<Value, (i64, String)> {
        self.ask(SCRIPT, json!({"script": script})).await
    }

    pub async fn next_notification(&mut self) -> Value {
        match self
            .heard
            .iter()
            .position(|message| message["method"].is_string())
        {
            Some(index) => self.heard.remove(index).unwrap(),

            None => loop {
                let message = self.receive().await;

                if message["method"].is_string() {
                    return message;
                }

                self.heard.push_back(message);
            },
        }
    }

    pub async fn hears(&mut self, method: &str) -> Value {
        self.is_sent(method).await["params"].take()
    }

    pub async fn hears_while_following(&mut self, method: &str, seen: &mut StatusTree) {
        loop {
            let mut message = self.next_notification().await;

            if message["method"] == method {
                return;
            }

            if message["method"] == STATUS_UPDATE {
                seen.merge(update_in(message["params"].take()).0);
            }
        }
    }

    pub async fn is_sent(&mut self, method: &str) -> Value {
        loop {
            let message = self.next_notification().await;

            if message["method"] == method {
                return message;
            }
        }
    }

    pub async fn introduce(&mut self, name: &str, kind: &str) -> Result<Value, (i64, String)> {
        self.ask(
            "server.connection.identify",
            json!({
                "client_name": name,
                "version": "0.0.1",
                "type": kind,
                "url": "https://example.org/agent"
            }),
        )
        .await
    }

    pub async fn next_update(&mut self) -> (StatusTree, f64) {
        update_in(self.hears(STATUS_UPDATE).await)
    }

    pub async fn follow(&mut self, seen: &mut StatusTree, holds: impl Fn(&StatusTree) -> bool) {
        while !holds(seen) {
            seen.merge(self.next_update().await.0);
        }
    }

    pub async fn subscribe(&mut self, objects: Value) -> StatusTree {
        let mut reply = self
            .ask(SUBSCRIBE, json!({"objects": objects}))
            .await
            .unwrap();

        assert!(reply["eventtime"].is_number());

        serde_json::from_value(reply["status"].take()).unwrap()
    }

    pub async fn leave(mut self) {
        self.socket.close(None).await.unwrap();
    }
}

fn update_in(params: Value) -> (StatusTree, f64) {
    serde_json::from_value(params).unwrap()
}

pub fn status(value: Value) -> StatusTree {
    serde_json::from_value(value).unwrap()
}

pub fn job_of(status: &StatusTree) -> JobState {
    status
        .read::<PrintStats>(PRINT_STATS)
        .unwrap_or_default()
        .state
}

pub fn no_computer() -> Host {
    Host::new(Machine::absent())
}
