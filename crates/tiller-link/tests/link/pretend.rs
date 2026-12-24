use std::time::Duration;

use futures_util::{SinkExt as _, StreamExt as _};
use serde_json::{Value, json};
use tiller_client::{Phase, SessionOptions};
use tiller_link::{Link, LinkOptions, Standing, Timing, Updates};
use tiller_protocol::calls::server::ClientKind;
use tokio::{
    net::{TcpListener, TcpStream},
    time::{sleep, timeout},
};
use tokio_tungstenite::{WebSocketStream, accept_async, tungstenite::Message};

use crate::held_port::HeldPort;

pub const PATIENCE: Duration = Duration::from_secs(20);
pub const NEVER: Duration = Duration::from_hours(1);
pub const HOSTNAME: &str = "voron";
pub const HARDWARE: &str = "d8:3a:dd:00:00:01";
pub const SCRIPT: &str = "printer.gcode.script";

pub struct PretendServer {
    listener: TcpListener,
    hardware: &'static str,
    pub port: u16,
}

pub struct Client {
    pub socket: WebSocketStream<TcpStream>,
    pub head: String,
    pub frames: Vec<String>,
    pub hardware: &'static str,
}

impl PretendServer {
    pub async fn start() -> Self {
        Self::listen_at(0).await
    }

    pub async fn start_at(port: &HeldPort) -> Self {
        Self::listen_at(port.number).await
    }

    async fn listen_at(port: u16) -> Self {
        let listener = TcpListener::bind(("127.0.0.1", port)).await.unwrap();
        let port = listener.local_addr().unwrap().port();

        Self {
            listener,
            hardware: HARDWARE,
            port,
        }
    }

    pub fn with_the_network_card(self, hardware: &'static str) -> Self {
        Self { hardware, ..self }
    }

    pub async fn accept(&self) -> Client {
        let (stream, _) = timeout(PATIENCE, self.listener.accept())
            .await
            .unwrap()
            .unwrap();

        Client {
            hardware: self.hardware,
            ..Client::welcome(stream).await
        }
    }

    pub async fn accept_and_open(&self) -> Client {
        let mut client = self.accept().await;

        client.answer_until("server.gcode_store").await;
        client
    }
}

impl Client {
    pub async fn welcome(stream: TcpStream) -> Self {
        let head = peek_the_head(&stream).await;

        Self {
            socket: accept_async(stream).await.unwrap(),
            head,
            frames: Vec::new(),
            hardware: HARDWARE,
        }
    }

    pub async fn next_request(&mut self) -> Value {
        loop {
            let message = timeout(PATIENCE, self.socket.next())
                .await
                .unwrap()
                .unwrap()
                .unwrap();

            if let Message::Text(text) = message {
                self.frames.push(text.to_string());

                return serde_json::from_str(&text).unwrap();
            }
        }
    }

    pub async fn answer_until(&mut self, last: &str) -> Vec<String> {
        let mut methods = Vec::new();

        loop {
            let request = self.next_request().await;
            let method = request["method"].as_str().unwrap().to_owned();

            self.answer(&request).await;
            methods.push(method.clone());

            if method == last {
                return methods;
            }
        }
    }

    pub async fn answer(&mut self, request: &Value) {
        if request["method"] == "tiller.access.prove_identity" {
            self.say(&json!({"jsonrpc": "2.0", "id": request["id"],
                "error":{"code":-32601,"message":"Method not found"}}))
                .await;
            return;
        }

        let result = match request["method"].as_str().unwrap() {
            "server.connection.identify" => json!({"connection_id": 1}),

            "server.info" => {
                json!({"klippy_connected": true, "klippy_state": "ready", "moonraker_version":"v0.9.3-0"})
            }

            "printer.info" => json!({
                "state": "ready",
                "state_message": "Printer is ready",
                "hostname": HOSTNAME
            }),
            "machine.system_info" => json!({
                "system_info": {"network": {"eth0": {"mac_address": self.hardware}}}
            }),
            "printer.objects.list" => json!({"objects": ["extruder"]}),
            "printer.objects.subscribe" => json!({
                "eventtime": 1.0,
                "status": {"extruder": {"temperature": 20.0, "target": 0.0, "power": 0.0}}
            }),
            "server.temperature_store" => json!({}),
            "server.gcode_store" => json!({"gcode_store": []}),
            _ => json!("ok"),
        };

        self.say(&json!({"jsonrpc": "2.0", "id": request["id"], "result": result}))
            .await;
    }

    pub async fn refuse_twice_for_want_of_a_key(&mut self) {
        for _ in 0..2 {
            let request = self.next_request().await;

            self.say(&json!({
                "jsonrpc": "2.0",
                "id": request["id"],
                "error": {"code": 401, "message": "Unauthorized"}
            }))
            .await;
        }
    }

    pub async fn methods_until_closed(&mut self) -> Vec<Value> {
        while let Some(Ok(message)) = timeout(PATIENCE, self.socket.next()).await.unwrap() {
            if let Message::Text(text) = message {
                self.frames.push(text.to_string());
            }
        }

        self.frames
            .iter()
            .map(|frame| serde_json::from_str::<Value>(frame).unwrap()["method"].clone())
            .collect()
    }

    pub async fn is_told_goodbye(&mut self) -> bool {
        while let Some(Ok(message)) = timeout(PATIENCE, self.socket.next()).await.unwrap() {
            if message.is_close() {
                return true;
            }
        }

        false
    }

    pub async fn heat_to(&mut self, celsius: f64) {
        self.say(&json!({
            "jsonrpc": "2.0",
            "method": "notify_status_update",
            "params": [{"extruder": {"temperature": celsius}}, 2.0]
        }))
        .await;
    }

    pub async fn say(&mut self, message: &Value) {
        self.socket
            .send(Message::text(message.to_string()))
            .await
            .unwrap();
    }
}

pub fn quick() -> Timing {
    Timing {
        first_wait: Duration::from_millis(20),
        longest_wait: Duration::from_millis(50),
        farewell: Duration::from_millis(200),
        ..Timing::default()
    }
}

pub async fn peek_the_head(stream: &TcpStream) -> String {
    let mut seen = vec![0; 16 * 1024];

    loop {
        let read = timeout(PATIENCE, stream.peek(&mut seen))
            .await
            .unwrap()
            .unwrap();
        let head = String::from_utf8_lossy(&seen[..read]).into_owned();

        if read == 0 || head.contains("\r\n\r\n") {
            return head;
        }

        sleep(Duration::from_millis(1)).await;
    }
}

pub fn link_to(port: u16, timing: Timing) -> (Link, Updates) {
    let address = format!("127.0.0.1:{port}").parse().unwrap();
    let session = SessionOptions::new("test", "0", ClientKind::Desktop);

    let options = LinkOptions {
        timing,
        ..LinkOptions::new(address, session)
    };

    Link::start(options).unwrap()
}

pub async fn until(link: &Link, updates: &Updates, holds: impl Fn(&Link) -> bool) {
    while !holds(link) {
        timeout(PATIENCE, updates.next()).await.unwrap().unwrap();
    }
}

pub fn phase(link: &Link) -> Phase {
    link.read(tiller_client::Session::phase)
}

pub fn is_live(link: &Link) -> bool {
    phase(link) == Phase::Live
}

pub fn is_waiting(link: &Link) -> bool {
    matches!(link.standing(), Standing::Waiting { .. })
}

pub fn nozzle(link: &Link) -> Option<f64> {
    link.read(|session| {
        session
            .printer()
            .heater("extruder")
            .map(|heater| heater.temperature)
    })
}
