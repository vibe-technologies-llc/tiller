use std::{sync::Arc, time::Duration};

use futures_util::{SinkExt as _, StreamExt as _};
use parking_lot::Mutex;
use serde_json::{Value, json};
use tiller_link::Address;
use tokio::{
    net::{TcpListener, TcpStream},
    runtime::{Builder, Runtime},
    sync::broadcast,
};
use tokio_tungstenite::{accept_async, tungstenite::Message};

const UNTIL_THE_PORT_IS_FREE: Duration = Duration::from_secs(5);

pub struct Server {
    port: u16,
    printer: Arc<Mutex<Printer>>,
    news: broadcast::Sender<String>,
    running: Option<Runtime>,
}

struct Printer {
    klippy: &'static str,
    status: Value,
    refusal: Option<&'static str>,
    heard: Vec<String>,
}

impl Printer {
    fn answer(&mut self, request: &Value) -> Value {
        let method = request["method"].as_str().unwrap();

        self.heard.push(match &request["params"]["script"] {
            Value::String(script) => script.clone(),
            _ => method.to_owned(),
        });

        let result = match method {
            "server.connection.identify" => json!({"connection_id": 1}),
            "server.info" => json!({"klippy_connected": true, "klippy_state": self.klippy}),
            "printer.info" => json!({
                "state": self.klippy,
                "state_message": format!("Klipper says {}", self.klippy),
                "hostname": "shed"
            }),

            "printer.objects.list" => {
                json!({"objects": self.status.as_object().unwrap().keys().collect::<Vec<_>>()})
            }

            "printer.objects.subscribe" => json!({"eventtime": 1.0, "status": self.status}),
            "server.temperature_store" => json!({}),
            "server.gcode_store" => json!({"gcode_store": []}),
            _ => json!("ok"),
        };

        match self.refusal {
            Some(words) if method == "printer.gcode.script" => json!({
                "jsonrpc": "2.0",
                "id": request["id"],
                "error": {"code": 400, "message": words}
            }),

            _ => json!({"jsonrpc": "2.0", "id": request["id"], "result": result}),
        }
    }
}

impl Server {
    pub fn start(klippy: &'static str, job: &str) -> Self {
        let printer = Printer {
            klippy,
            status: json!({
                "webhooks": {
                    "state": klippy,
                    "state_message": format!("Klipper says {klippy}")
                },
                "toolhead": {"homed_axes": "", "extruder": "extruder"},
                "extruder": {"temperature": 20.0, "target": 0.0, "power": 0.0},
                "print_stats": {"state": job, "filename": "benchy.gcode"},
                "pause_resume": {"is_paused": job == "paused"},
                "virtual_sdcard": {"progress": 0.25, "is_active": job == "printing"}
            }),
            refusal: None,
            heard: Vec::new(),
        };
        let mut server = Self {
            port: 0,
            printer: Arc::new(Mutex::new(printer)),
            news: broadcast::channel(16).0,
            running: None,
        };

        server.come_back();
        server
    }

    pub fn address(&self) -> Address {
        format!("127.0.0.1:{}", self.port).parse().unwrap()
    }

    pub fn heard(&self, wanted: &str) -> usize {
        let printer = self.printer.lock();

        printer.heard.iter().filter(|said| *said == wanted).count()
    }

    pub fn refuse_scripts(&self, words: &'static str) {
        self.printer.lock().refusal = Some(words);
    }

    pub fn report(&self, status: &Value) {
        let news = json!({
            "jsonrpc": "2.0",
            "method": "notify_status_update",
            "params": [status, 2.0]
        });

        self.news.send(news.to_string()).unwrap();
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

        self.port = listener.local_addr().unwrap().port();
        runtime.spawn(welcome(
            listener,
            Arc::clone(&self.printer),
            self.news.clone(),
        ));
        self.running = Some(runtime);
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.go_away();
    }
}

async fn welcome(
    listener: TcpListener,
    printer: Arc<Mutex<Printer>>,
    news: broadcast::Sender<String>,
) {
    while let Ok((stream, _)) = listener.accept().await {
        tokio::spawn(talk(stream, Arc::clone(&printer), news.subscribe()));
    }
}

async fn talk(
    stream: TcpStream,
    printer: Arc<Mutex<Printer>>,
    mut news: broadcast::Receiver<String>,
) {
    let Ok(mut socket) = accept_async(stream).await else {
        return;
    };

    loop {
        let said = tokio::select! {
            Ok(said) = news.recv() => said,

            heard = socket.next() => match heard {
                Some(Ok(Message::Text(text))) => {
                    let request = serde_json::from_str(&text).unwrap();

                    printer.lock().answer(&request).to_string()
                }

                Some(Ok(_)) => continue,
                Some(Err(_)) | None => return,
            },
        };

        if socket.send(Message::text(said)).await.is_err() {
            return;
        }
    }
}
