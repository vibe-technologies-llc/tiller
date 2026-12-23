use std::{sync::Arc, time::Duration};

use futures_util::{SinkExt as _, StreamExt as _};
use parking_lot::Mutex;
use serde_json::{Value, json};
use tiller_link::Address;
use tokio::{
    io::{AsyncReadExt as _, AsyncWriteExt as _},
    net::{TcpListener, TcpStream},
    runtime::{Builder, Runtime},
    sync::broadcast,
};
use tokio_tungstenite::{accept_async, tungstenite::Message};

pub const KEY: &str = "0f1e2d3c4b5a69788796a5b4c3d2e1f0";
pub const PASSWORD: &str = "correct horse";
pub const PASS: &str = "refresh-";

const UNAUTHORIZED: &str = "Unauthorized";

const PICTURE_ASKED_FOR: [u8; 33] = *b"GET /server/files/gcodes/.thumbs/";
const PICTURE: &[u8] = include_bytes!("dot.png");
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
    host: Option<&'static str>,
    forces_logins: bool,
    sign_ins: usize,
    heard: Vec<String>,
    prints: Vec<Value>,
}

#[derive(Default)]
struct Visitor {
    is_known: bool,
}

impl Printer {
    fn answer_at_the_door(&mut self, visitor: &mut Visitor, request: &Value) -> Value {
        let params = &request["params"];
        let is_let_in = visitor.is_known || !self.forces_logins;

        let answer = match request["method"].as_str().unwrap() {
            "access.login" if params["password"] == PASSWORD => {
                self.sign_ins += 1;
                visitor.is_known = true;

                Ok(json!({
                    "username": params["username"],
                    "token": self.access_token(),
                    "refresh_token": self.pass(),
                    "action": "user_logged_in",
                    "source": "moonraker"
                }))
            }

            "access.login" => Err((400, "Invalid Password")),

            "access.refresh_jwt" if params["refresh_token"] == self.pass() => Ok(json!({
                "username": "anna",
                "token": self.access_token(),
                "action": "user_jwt_refresh",
                "source": "moonraker"
            })),

            "access.refresh_jwt" => Err((-32602, "Invalid Refresh Token")),

            "access.logout" => {
                self.sign_ins += 1;
                visitor.is_known = false;
                Ok(json!({"username": "anna", "action": "user_logged_out"}))
            }

            "server.connection.identify" => {
                let shows_a_key =
                    params["api_key"].is_string() || params["access_token"].is_string();
                let is_right =
                    params["api_key"] == KEY || params["access_token"] == self.access_token();

                if shows_a_key && !is_right {
                    Err((-32602, "Invalid API Key"))
                } else if is_right || is_let_in {
                    visitor.is_known |= is_right;
                    Ok(json!({"connection_id": 1}))
                } else {
                    Err((-32602, UNAUTHORIZED))
                }
            }

            _ if is_let_in => return self.answer(request),
            _ => Err((-32602, UNAUTHORIZED)),
        };

        self.heard
            .push(request["method"].as_str().unwrap().to_owned());

        match answer {
            Ok(result) => json!({"jsonrpc": "2.0", "id": request["id"], "result": result}),

            Err((code, message)) => json!({
                "jsonrpc": "2.0",
                "id": request["id"],
                "error": {"code": code, "message": message}
            }),
        }
    }

    fn access_token(&self) -> String {
        format!("access-{}", self.sign_ins)
    }

    fn pass(&self) -> String {
        format!("{PASS}{}", self.sign_ins)
    }

    fn answer(&mut self, request: &Value) -> Value {
        let method = request["method"].as_str().unwrap();

        self.heard.push(match &request["params"]["script"] {
            Value::String(script) => script.clone(),
            _ => method.to_owned(),
        });

        let result = match method {
            "server.info" => json!({
                "klippy_connected": true,
                "klippy_state": self.klippy,
                "moonraker_version": "v0.9.3",
                "components": ["history"]
            }),
            "printer.info" => json!({
                "state": self.klippy,
                "state_message": format!("Klipper says {}", self.klippy),
                "hostname": "shed"
            }),

            "printer.objects.list" => {
                json!({"objects": self.status.as_object().unwrap().keys().collect::<Vec<_>>()})
            }

            "printer.objects.subscribe" => json!({"eventtime": 1.0, "status": self.status}),
            "server.files.metadata" => json!({
                "filename": request["params"]["filename"],
                "thumbnails": [{
                    "width": 300, "height": 300, "size": PICTURE.len(),
                    "relative_path": ".thumbs/benchy.png"
                }]
            }),

            "server.history.list" => {
                let place = |name: &str| {
                    usize::try_from(request["params"][name].as_u64().unwrap()).unwrap()
                };
                let page: Vec<_> = self
                    .prints
                    .iter()
                    .skip(place("start"))
                    .take(place("limit"))
                    .collect();

                json!({"count": page.len(), "jobs": page})
            }

            "server.history.totals" => json!({
                "job_totals": {
                    "total_jobs": self.prints.len(),
                    "total_time": 500_000.0,
                    "total_print_time": 400_000.0,
                    "total_filament_used": 1_234_567.0,
                    "longest_job": 90_000.0,
                    "longest_print": 80_000.0
                },
                "auxiliary_totals": []
            }),

            "server.history.delete_job" => {
                let id = &request["params"]["uid"];

                self.prints.retain(|print| print["job_id"] != *id);
                json!({"deleted_jobs": [id]})
            }

            "server.config" => json!({
                "config": {"server": {"port": 7125}, "cloudflare": {"host": self.host}},
                "orig": {},
                "files": []
            }),
            "machine.system_info" => json!({"system_info": {"network": {"eth0": {
                "mac_address": "d8:3a:dd:00:00:01",
                "ip_addresses": [
                    {"family": "ipv4", "address": "192.168.1.20", "is_link_local": false}
                ]
            }}}}),
            "server.temperature_store" => json!({}),
            "printer.gcode.help" => json!({"BED_MESH_CLEAR": "Clear the Mesh"}),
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
                "configfile": {"settings": {
                    "heater_bed": {"min_temp": 0, "max_temp": 110}
                }},
                "extruder": {"temperature": 20.0, "target": 0.0, "power": 0.0},
                "heater_bed": {"temperature": 20.0, "target": 0.0, "power": 0.0},
                "print_stats": {"state": job, "filename": "benchy.gcode"},
                "pause_resume": {"is_paused": job == "paused"},
                "virtual_sdcard": {"progress": 0.25, "is_active": job == "printing"}
            }),
            refusal: None,
            host: None,
            forces_logins: false,
            sign_ins: 0,
            heard: Vec::new(),
            prints: Vec::new(),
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

    pub fn that_loads_filament() -> Self {
        let server = Self::start("ready", "standby");

        {
            let status = &mut server.printer.lock().status;

            status["configfile"]["settings"]["gcode_macro load_filament"] = json!({
                "description": "Load filament",
                "gcode": "{% set length = params.LENGTH|default(50) %}"
            });
            status["gcode_macro LOAD_FILAMENT"] = json!({});
        }

        server
    }

    pub fn equipped(job: &str) -> Self {
        let server = Self::start("ready", job);

        server.equip();
        server
    }

    fn equip(&self) {
        let mut printer = self.printer.lock();
        let settings = json!({
            "output_pin psu": {"pwm": false},
            "neopixel hood": {"color_order": ["GRB"]},
            "neopixel strip": {"color_order": ["GRB", "GRB"]},
            "gcode_macro load": {
                "gcode": "M109 S{params.TEMP|default(215)}\nM117 {params.NAME}"
            }
        });
        let objects = json!({
            "fan": {"speed": 0.4, "rpm": 1_200.0},
            "heater_fan hotend": {"speed": 1.0, "rpm": null},
            "output_pin psu": {"value": 0.0},
            "neopixel hood": {"color_data": [[1.0, 0.5, 0.0, 0.0]]},
            "neopixel strip": {"color_data": [[0.0, 0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 0.0]]},
            "gcode_macro LOAD": {},
            "gcode_macro PARK": {},
            "gcode_macro _INSIDE": {}
        });

        printer.status["configfile"]["settings"]
            .as_object_mut()
            .unwrap()
            .extend(settings.as_object().unwrap().clone());
        printer
            .status
            .as_object_mut()
            .unwrap()
            .extend(objects.as_object().unwrap().clone());
    }

    pub fn that_printed(newest_first: Vec<Value>) -> Self {
        let server = Self::start("ready", "standby");

        server.printer.lock().prints = newest_first;
        server
    }

    pub fn finish_a_print(&self, print: &Value) {
        self.printer.lock().prints.insert(0, print.clone());
        self.tell(
            "notify_history_changed",
            &json!([{"action": "finished", "job": print}]),
        );
    }

    pub fn that_forces_logins() -> Self {
        let server = Self::start("ready", "standby");

        server.printer.lock().forces_logins = true;
        server
    }

    pub fn is_served_under(&self, host: &'static str) {
        self.printer.lock().host = Some(host);
    }

    pub fn sign_everybody_out(&self) {
        self.printer.lock().sign_ins += 1;
    }

    pub fn address(&self) -> Address {
        format!("127.0.0.1:{}", self.port).parse().unwrap()
    }

    pub fn heard(&self, wanted: &str) -> usize {
        let printer = self.printer.lock();

        printer.heard.iter().filter(|said| *said == wanted).count()
    }

    pub fn heard_of(&self, command: &str) -> Vec<String> {
        let printer = self.printer.lock();

        printer
            .heard
            .iter()
            .filter(|said| said.split_whitespace().next() == Some(command))
            .cloned()
            .collect()
    }

    pub fn refuse_scripts(&self, words: &'static str) {
        self.printer.lock().refusal = Some(words);
    }

    pub fn report(&self, status: &Value) {
        self.tell("notify_status_update", &json!([status, 2.0]));
    }

    fn tell(&self, method: &str, params: &Value) {
        let news = json!({"jsonrpc": "2.0", "method": method, "params": params});

        self.news.send(news.to_string()).unwrap();
    }

    pub fn say(&self, line: &str) {
        let news = json!({
            "jsonrpc": "2.0",
            "method": "notify_gcode_response",
            "params": [line]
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

async fn is_for_a_picture(stream: &TcpStream) -> bool {
    let mut start = [0; PICTURE_ASKED_FOR.len()];

    stream.peek(&mut start).await.is_ok() && start == PICTURE_ASKED_FOR
}

async fn hand_out_the_picture(mut stream: TcpStream) {
    let head = format!(
        "HTTP/1.0 200 OK\r\nContent-Length: {}\r\n\r\n",
        PICTURE.len()
    );
    let mut asked = Vec::new();

    let _the_app_may_be_gone = async {
        while !asked.ends_with(b"\r\n\r\n") {
            asked.push(stream.read_u8().await?);
        }

        stream.write_all(head.as_bytes()).await?;
        stream.write_all(PICTURE).await?;
        stream.shutdown().await
    }
    .await;
}

async fn talk(
    stream: TcpStream,
    printer: Arc<Mutex<Printer>>,
    mut news: broadcast::Receiver<String>,
) {
    if is_for_a_picture(&stream).await {
        hand_out_the_picture(stream).await;
        return;
    }

    let Ok(mut socket) = accept_async(stream).await else {
        return;
    };
    let mut visitor = Visitor::default();

    loop {
        let said = tokio::select! {
            Ok(said) = news.recv() => said,

            heard = socket.next() => match heard {
                Some(Ok(Message::Text(text))) => {
                    let request = serde_json::from_str(&text).unwrap();

                    printer
                        .lock()
                        .answer_at_the_door(&mut visitor, &request)
                        .to_string()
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
