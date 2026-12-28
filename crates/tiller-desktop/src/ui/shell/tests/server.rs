use std::{
    collections::BTreeMap,
    io::{Cursor, Write as _},
    sync::Arc,
    time::Duration,
};

use futures_util::{SinkExt as _, StreamExt as _};
use parking_lot::Mutex;
use percent_encoding::percent_decode_str;
use serde_json::{Value, json};
use tiller_link::Address;
use tokio::{
    io::{AsyncReadExt as _, AsyncWriteExt as _},
    net::{TcpListener, TcpStream},
    runtime::{Builder, Runtime},
    sync::broadcast,
};
use tokio_tungstenite::{accept_async, tungstenite::Message};

use super::{
    held_port::HeldPort,
    lined_up::LinedUp,
    pretend_cameras::{PretendCameras, SIGNALS_BELOW, target_of, target_of_a_signal},
    pretend_host::PretendHost,
    pretend_lights::PretendLights,
    pretend_notices::PretendNotices,
    pretend_sensors::PretendSensors,
    pretend_setup::PretendSetup,
    pretend_spools::PretendSpools,
    pretend_updates::PretendUpdates,
    recorder::Recorder,
};

pub const KEY: &str = "0f1e2d3c4b5a69788796a5b4c3d2e1f0";
pub const RENEWED_KEY: &str = "renewed-api-key";
pub const PASSWORD: &str = "correct horse";
pub const PASS: &str = "refresh-";

pub const NETWORK_CARD: &str = "d8:3a:dd:00:00:01";
const IMPORT: &str = "tiller.history.import";
pub const NOBODY: &str = "none.local";
const UNAUTHORIZED: &str = "Unauthorized";

const FILE_ASKED_FOR: &[u8] = b"GET /server/files/";
const PACKED_ASKED_FOR: &[u8] = b"GET /tiller/files/";
const FILE_HANDED_OVER: &[u8] = b"POST /server/files";
const FOLDER_OF_PICTURES: &str = "gcodes/.thumbs/";
const UPLOAD: &str = "upload";
const PICTURE: &[u8] = include_bytes!("dot.png");
const UNTIL_NOBODY_LISTENS: Duration = Duration::from_secs(5);

pub fn a_report_of(findings: u64) -> Value {
    let findings: Vec<_> = (1..=findings)
        .map(|number| {
            json!({
                "check": "reach",
                "severity": match number % 3 {
                    0 => "ends_the_print",
                    1 => "can_harm",
                    _ => "worth_a_look",
                },
                "certainty": "certain",
                "title": format!("Finding {number}"),
                "explanation": format!("Mend it like {number}"),
                "place": {
                    "line": number * 10, "line_starts_at": number * 100, "from": 0, "to": 2
                },
                "count": 1
            })
        })
        .collect();

    json!({
        "findings": findings,
        "left_out": 0,
        "lines": 500,
        "bytes": 9_000,
        "lines_too_long": 0,
        "is_complete": true,
        "knows_the_printer": true,
        "looked_at": [{
            "check": "homing", "title": "Moving before homing", "is_checked": false,
            "words": "Switched off"
        }],
        "not_followed": [],
        "summary": "Things were found."
    })
}

#[derive(Clone, Copy)]
pub enum PackMode {
    Whole,
    BreaksOff,
    Stalls,
    Busy,
    NotFound,
}

pub struct Server {
    port: HeldPort,
    printer: Arc<Mutex<Printer>>,
    news: broadcast::Sender<String>,
    running: Option<Runtime>,
}

struct Printer {
    klippy: &'static str,
    status: Value,
    refusal: Option<(&'static str, &'static str)>,
    lose_answer: Option<&'static str>,
    host: Option<&'static str>,
    forces_logins: bool,
    api_key: &'static str,
    users: Vec<String>,
    network_card: &'static str,
    sign_ins: usize,
    heard: Vec<String>,
    prints: Vec<Value>,
    database: Value,
    queue: Option<LinedUp>,
    setup: Option<PretendSetup>,
    computer: Option<PretendHost>,
    recorder: Option<Recorder>,
    cameras: Option<PretendCameras>,
    updates: Option<PretendUpdates>,
    spools: Option<PretendSpools>,
    lights: Option<PretendLights>,
    has_sensors: bool,
    notices: Option<PretendNotices>,
    check: Option<Value>,
    rendering: Option<Value>,
    files: BTreeMap<String, String>,
    pack_mode: Option<PackMode>,
    packed_items: Vec<String>,
    changed_at: f64,
    issued: usize,
    unspent: Vec<String>,
    spent: usize,
    refused_pictures: usize,
    news: broadcast::Sender<String>,
}

#[derive(Default)]
struct Form<'a> {
    fields: Vec<(&'a str, &'a str)>,
    file: &'a str,
    text: &'a str,
}

#[derive(Default)]
struct Visitor {
    is_known: bool,
    used_key: bool,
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
                let is_right = params["api_key"] == self.api_key
                    || params["access_token"] == self.access_token();

                if shows_a_key && !is_right {
                    Err((-32602, "Invalid API Key"))
                } else if is_right || is_let_in {
                    visitor.is_known |= is_right;
                    visitor.used_key = params["api_key"] == self.api_key;
                    Ok(json!({"connection_id": 1}))
                } else {
                    Err((-32602, UNAUTHORIZED))
                }
            }

            "access.get_user" if is_let_in => {
                let name = if visitor.used_key {
                    "_API_KEY_USER_"
                } else {
                    "anna"
                };

                Ok(json!({"username":name,"source":"moonraker"}))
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

        if let Some(answer) = self.answer_about_the_queue(method, request) {
            return answer;
        }

        if method == "tiller.files.pack" && matches!(self.pack_mode, Some(PackMode::NotFound)) {
            return json!({
                "jsonrpc": "2.0",
                "id": request["id"],
                "error": {"code": -32601, "message": "Method not found"}
            });
        }

        let nobody_is_there = (method == IMPORT && request["params"]["from"] == NOBODY)
            .then_some((IMPORT, "nobody answered there"));
        let refusal = self.refusal.filter(|(refused, _)| method == *refused);

        if let Some((_, words)) = refusal.or(nobody_is_there) {
            return json!({
                "jsonrpc": "2.0",
                "id": request["id"],
                "error": {"code": 400, "message": words}
            });
        }

        let params = &request["params"];
        let by_a_part = self
            .setup
            .as_mut()
            .and_then(|setup| setup.answer(method, params))
            .or_else(|| self.computer.as_mut()?.answer(method, params))
            .or_else(|| self.recorder.as_mut()?.answer(method, params))
            .or_else(|| self.cameras.as_ref()?.answer(method, params))
            .or_else(|| self.updates.as_mut()?.answer(method))
            .or_else(|| self.spools.as_mut()?.answer(method, params))
            .or_else(|| self.lights.as_mut()?.answer(method, params))
            .or_else(|| {
                self.has_sensors
                    .then(|| PretendSensors::answer(method))
                    .flatten()
            })
            .or_else(|| self.notices.as_mut()?.answer(method, params));
        let result = by_a_part.unwrap_or_else(|| self.result_of(method, request));

        json!({"jsonrpc": "2.0", "id": request["id"], "result": result})
    }

    fn result_of(&mut self, method: &str, request: &Value) -> Value {
        if method.starts_with("access.") {
            return self.answer_about_access(method, request);
        }

        match method {
            "server.info" => json!({
                "klippy_connected": true,
                "klippy_state": self.klippy,
                "moonraker_version": "v0.9.3",
                "components": self.components(),
                "warnings": self.warnings()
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
                "size": self.size_of(&request["params"]["filename"]),
                "modified": self.changed_at,
                "filament_type": "PLA",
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

            IMPORT => json!({
                "moonraker": "http://old.local:7125",
                "new": 2,
                "already_there": 0,
                "recorded_by_both": 0,
                "not_here_any_more": 0,
                "not_over_yet": 0,
                "left_out": []
            }),

            "server.history.delete_job" => {
                let id = &request["params"]["uid"];

                self.prints.retain(|print| print["job_id"] != *id);
                json!({"deleted_jobs": [id]})
            }

            _ if method.starts_with("server.database.") => {
                self.keep_or_tell(method, &request["params"])
            }

            "tiller.files.pack" => self.pack_files(&request["params"]),

            "tiller.files.check" => {
                let mut check = self.check.clone().unwrap_or_default();

                check["filename"] = request["params"]["filename"].clone();
                check
            }

            "tiller.macros.try_out" => json!({
                "rendering": self.rendering.clone().unwrap_or_default(),
                "report": a_report_of(0)
            }),

            "server.config" | "machine.system_info" => self.answer_about_the_host(method),

            "server.files.roots" | "server.files.get_directory" | "server.files.move" => {
                self.answer_about_files(method, &request["params"])
            }

            "server.files.list" => self.listed(request["params"]["root"].as_str().unwrap()),

            "server.temperature_store" => json!({}),
            "printer.gcode.help" => json!({"BED_MESH_CLEAR": "Clear the Mesh"}),
            "server.gcode_store" => json!({"gcode_store": []}),
            _ => json!("ok"),
        }
    }

    fn pack_files(&mut self, params: &Value) -> Value {
        self.packed_items = params["items"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect();

        json!({
            "path": "/tiller/files/packed/secret-1",
            "filename": "collection.zip"
        })
    }

    fn answer_about_access(&mut self, method: &str, request: &Value) -> Value {
        match method {
            "access.users.list" => {
                let users = self
                    .users
                    .iter()
                    .map(|name| json!({"username":name,"source":"moonraker"}))
                    .collect::<Vec<_>>();

                json!({"users":users})
            }

            "access.post_user" => {
                let name = request["params"]["username"].as_str().unwrap();

                self.users.push(name.to_owned());
                json!({"username":name,"source":"moonraker","action":"user_created","token":"new","refresh_token":"new-pass"})
            }

            "access.delete_user" => {
                let name = &request["params"]["username"];

                self.users.retain(|user| user != name);
                json!({"username":name,"action":"user_deleted"})
            }

            "access.user.password" => json!({"username":"anna","action":"user_password_reset"}),
            "access.get_api_key" => json!(self.api_key),

            "access.post_api_key" => {
                self.api_key = RENEWED_KEY;
                json!(self.api_key)
            }

            "access.oneshot_token" => self.token_for_one_errand(),
            _ => json!("ok"),
        }
    }

    fn token_for_one_errand(&mut self) -> Value {
        self.issued += 1;

        let token = format!("ONESHOT{}", self.issued);

        self.unspent.push(token.clone());
        json!(token)
    }

    fn answer_about_the_queue(&mut self, method: &str, request: &Value) -> Option<Value> {
        let queue = self.queue.as_mut().filter(|_| {
            method.starts_with("server.job_queue.") || method.starts_with("tiller.queue.")
        })?;
        let answer = queue.answer(method, &request["params"]);

        if answer.is_ok() && queue.has_changed() {
            let _nobody_may_listen = self.news.send(queue.change().to_string());
        }

        Some(match answer {
            Ok(result) => json!({"jsonrpc": "2.0", "id": request["id"], "result": result}),

            Err(words) => json!({
                "jsonrpc": "2.0",
                "id": request["id"],
                "error": {"code": 409, "message": words}
            }),
        })
    }

    fn answer_about_the_host(&self, method: &str) -> Value {
        if method == "server.config" {
            return json!({
                "config": {
                    "server": {"port": 7125}, "cloudflare": {"host": self.host},
                    "cameras": {"paths": {SIGNALS_BELOW: "http://127.0.0.1"}}
                },
                "orig": {},
                "files": []
            });
        }

        json!({"system_info": {"network": {"eth0": {
            "mac_address": self.network_card,
            "ip_addresses": [
                {"family": "ipv4", "address": "192.168.1.20", "is_link_local": false}
            ]
        }}}})
    }

    fn warnings(&self) -> Vec<&'static str> {
        let of_the_computer = self.computer.as_ref().map(|_| "something is amiss");
        let of_the_updates = self.updates.as_ref().and_then(PretendUpdates::warning);

        of_the_computer.into_iter().chain(of_the_updates).collect()
    }

    fn components(&self) -> Vec<&'static str> {
        let of_the_queue: &[&str] = match self.queue {
            Some(_) => &["job_queue", "tiller"],
            None if self.setup.is_some() => &["tiller"],
            None => &[],
        };
        let of_the_recorder: &[&str] = match self.recorder {
            Some(_) => &["timelapse", "webcam", "tiller"],
            None => &[],
        };

        let of_the_updates: &[&str] = match self.updates {
            Some(_) => &[PretendUpdates::PART, "tiller"],
            None => &[],
        };

        let of_the_cameras: &[&str] = match self.cameras {
            Some(_) => &["webcam", "tiller"],
            None => &[],
        };

        let of_the_checks: &[&str] = match (&self.check, &self.rendering) {
            (None, None) => &[],
            _ => &["tiller"],
        };

        ["history"]
            .into_iter()
            .chain(self.forces_logins.then_some("authorization"))
            .chain(of_the_queue.iter().copied())
            .chain(self.computer.as_ref().map(|_| "power"))
            .chain(of_the_recorder.iter().copied())
            .chain(of_the_updates.iter().copied())
            .chain(of_the_checks.iter().copied())
            .chain(of_the_cameras.iter().copied())
            .chain(self.spools.as_ref().map(|_| PretendSpools::PART))
            .chain(self.lights.as_ref().map(|_| PretendLights::PART))
            .chain(self.has_sensors.then_some(PretendSensors::PART))
            .chain(self.notices.as_ref().map(|_| PretendNotices::PART))
            .chain(self.pack_mode.map(|_| "tiller"))
            .collect()
    }

    fn keep_or_tell(&mut self, method: &str, item: &Value) -> Value {
        if method.ends_with("delete_item") {
            return self.let_go_of(item);
        }

        let namespace = item["namespace"].as_str().unwrap();
        let place = item["key"]
            .as_array()
            .into_iter()
            .flatten()
            .fold(&mut self.database[namespace], |place, part| {
                &mut place[part.as_str().unwrap()]
            });

        if let Some(value) = item.get("value") {
            *place = value.clone();
        }

        json!({"namespace": namespace, "key": item["key"], "value": place})
    }

    fn let_go_of(&mut self, item: &Value) -> Value {
        let path: Vec<_> = item["key"].as_array().into_iter().flatten().collect();
        let (last, above) = path.split_last().unwrap();
        let namespace = item["namespace"].as_str().unwrap();

        above
            .iter()
            .fold(&mut self.database[namespace], |place, part| {
                &mut place[part.as_str().unwrap()]
            })
            .as_object_mut()
            .and_then(|above| above.remove(last.as_str().unwrap()))
            .unwrap_or_default()
    }

    fn lets_a_picture_out(&mut self, target: &str) -> bool {
        if !self.forces_logins {
            return true;
        }

        let fresh = target
            .split_once("token=")
            .and_then(|(_, token)| self.unspent.iter().position(|unspent| unspent == token));

        if let Some(at) = fresh {
            self.unspent.remove(at);
            self.spent += 1;
            true
        } else {
            self.refused_pictures += 1;
            false
        }
    }

    fn answer_about_files(&mut self, method: &str, params: &Value) -> Value {
        let place = |name: &str| params[name].as_str().unwrap();

        match method {
            "server.files.roots" => json!([
                {"name": "gcodes", "path": "/data/gcodes", "permissions": "rw"},
                {"name": "config", "path": "/data/config", "permissions": "rw"},
                {"name": "logs", "path": "/data/logs", "permissions": "r"},
                {"name": "timelapse", "path": "/data/timelapse", "permissions": "rw"}
            ]),

            "server.files.get_directory" => self.folder(place("path")),

            _ => {
                let text = self.files.remove(place("source")).unwrap_or_default();

                self.files.insert(place("dest").to_owned(), text);
                json!("ok")
            }
        }
    }

    fn take_an_upload(&mut self, body: &str) -> Value {
        self.heard.push(format!("{UPLOAD} {body}"));

        let form = Form::of(body);
        let (root, folder) = (form.said("root"), form.said("path"));

        let path = if folder.is_empty() {
            form.file.to_owned()
        } else {
            format!("{folder}/{}", form.file)
        };

        self.changed_at += 1.0;
        self.files
            .insert(format!("{root}/{path}"), form.text.to_owned());

        json!({
            "action": "create_file",
            "item": {
                "root": root,
                "path": path,
                "modified": self.changed_at,
                "size": form.text.len(),
                "permissions": "rw"
            },
            "print_started": false,
            "print_queued": false
        })
    }

    fn size_of(&self, gcode: &Value) -> usize {
        let path = format!("gcodes/{}", gcode.as_str().unwrap_or_default());

        self.files.get(&path).map_or(1_000, String::len)
    }

    fn folder(&self, path: &str) -> Value {
        let mut folders = BTreeMap::new();
        let mut files = Vec::new();

        for (name, text) in &self.files {
            let inside = name
                .strip_prefix(path)
                .and_then(|rest| rest.strip_prefix('/'));

            match inside.map(|rest| rest.split_once('/').ok_or(rest)) {
                None => {}

                Some(Ok((folder, _))) => {
                    folders.insert(
                        folder,
                        json!({
                            "dirname": folder,
                            "modified": self.changed_at,
                            "size": 40,
                            "permissions": "rw"
                        }),
                    );
                }

                Some(Err(file)) => files.push(json!({
                    "filename": file,
                    "modified": self.changed_at,
                    "size": text.len(),
                    "permissions": "rw"
                })),
            }
        }

        json!({
            "dirs": folders.into_values().collect::<Vec<_>>(),
            "files": files,
            "disk_usage": {"total": 3_000_000, "used": 1_000_000, "free": 2_000_000},
            "root_info": {"name": path.split('/').next(), "permissions": "rw"}
        })
    }

    fn listed(&self, root: &str) -> Value {
        self.files
            .iter()
            .filter_map(|(path, text)| {
                let path = path.strip_prefix(root)?.strip_prefix('/')?;

                Some(json!({
                    "path": path,
                    "modified": self.changed_at,
                    "size": text.len(),
                    "permissions": "rw"
                }))
            })
            .collect()
    }
}

impl<'a> Form<'a> {
    fn of(body: &'a str) -> Self {
        let mut form = Self::default();
        let Some((boundary, _)) = body.split_once("\r\n") else {
            return form;
        };

        for part in body.split(boundary) {
            let Some((head, inside)) = part.split_once("\r\n\r\n") else {
                continue;
            };
            let inside = inside.strip_suffix("\r\n").unwrap_or(inside);
            let named = |name: &str| {
                let (_, rest) = head.split_once(&format!("{name}=\""))?;

                rest.split_once('"').map(|(said, _)| said)
            };

            match named("filename") {
                Some(file) => (form.file, form.text) = (file, inside),
                None => form
                    .fields
                    .push((named(" name").unwrap_or_default(), inside)),
            }
        }

        form
    }

    fn said(&self, wanted: &str) -> &'a str {
        self.fields
            .iter()
            .find(|(name, _)| *name == wanted)
            .map_or("", |(_, said)| said)
    }
}

impl Server {
    pub fn start(klippy: &'static str, job: &str) -> Self {
        let news = broadcast::channel(16).0;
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
            lose_answer: None,
            host: None,
            forces_logins: false,
            api_key: KEY,
            users: vec!["anna".to_owned()],
            network_card: NETWORK_CARD,
            sign_ins: 0,
            heard: Vec::new(),
            prints: Vec::new(),
            database: json!({}),
            queue: None,
            setup: None,
            computer: None,
            recorder: None,
            cameras: None,
            updates: None,
            spools: None,
            lights: None,
            has_sensors: false,
            notices: None,
            check: None,
            rendering: None,
            files: BTreeMap::new(),
            pack_mode: None,
            packed_items: Vec::new(),
            changed_at: 1.0,
            issued: 0,
            unspent: Vec::new(),
            spent: 0,
            refused_pictures: 0,
            news: news.clone(),
        };

        let mut server = Self {
            port: HeldPort::take(),
            printer: Arc::new(Mutex::new(printer)),
            news,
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

    pub fn with_a_bed_mesh(job: &str, mesh: &Value) -> Self {
        let server = Self::start("ready", job);

        {
            let status = &mut server.printer.lock().status;

            status["bed_mesh"] = mesh.clone();
            status["probe"] = json!({"last_query": false});
            status["configfile"]["settings"]["probe"] = json!({"z_offset": 1.5});
            status["configfile"]["settings"]["bed_mesh"] = json!({
                "mesh_min": [10.0, 10.0],
                "mesh_max": [210.0, 210.0],
                "probe_count": [3, 3]
            });
        }

        server
    }

    pub fn that_labels_parts(job: &str, names: &[&str]) -> Self {
        let server = Self::start("ready", job);
        let objects: Vec<_> = names.iter().map(|name| json!({"name": name})).collect();

        server.printer.lock().status["exclude_object"] = json!({
            "objects": objects,
            "excluded_objects": [],
            "current_object": names.first()
        });
        server
    }

    pub fn equipped(job: &str) -> Self {
        let server = Self::start("ready", job);

        server.equip();
        server
    }

    pub fn that_knows_its_limits() -> Self {
        let server = Self::equipped("standby");

        server.printer.lock().status["configfile"]["settings"]
            .as_object_mut()
            .unwrap()
            .extend(
                json!({
                    "printer": {
                        "kinematics": "cartesian", "max_velocity": 300.0, "max_accel": 3000.0
                    },
                    "extruder": {"min_temp": 5.0, "max_temp": 280.0, "min_extrude_temp": 170.0},
                    "gcode_macro park": {"gcode": "G91\nG1 Z10"}
                })
                .as_object()
                .unwrap()
                .clone(),
            );
        server
    }

    pub fn renders_macros_as(&self, rendering: Value) {
        let mut printer = self.printer.lock();

        printer.status["configfile"]["settings"]["stepper_z"] =
            json!({"position_min": -3.0, "position_max": 200.0});
        printer.rendering = Some(rendering);
    }

    pub fn equip(&self) {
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

    pub fn that_lined_up(files: &[&str]) -> Self {
        let server = Self::start("ready", "standby");

        server.printer.lock().queue = Some(LinedUp::of(files));
        server
    }

    pub fn that_lacks_the_macros() -> Self {
        let server = Self::start("ready", "standby");

        server.printer.lock().setup = Some(PretendSetup::bare());
        server
    }

    pub fn on_a_computer(job: &str) -> Self {
        let server = Self::start("ready", job);

        server.printer.lock().computer = Some(PretendHost::default());
        server.keep("logs/klippy.log", "Klipper wrote this");
        server
    }

    pub fn that_updates(job: &str) -> Self {
        let server = Self::on_a_computer(job);

        server.printer.lock().updates = Some(PretendUpdates::with_two_commits_to_come());
        server
    }

    pub fn that_keeps_spools(job: &str) -> Self {
        let server = Self::start("ready", job);

        server.printer.lock().spools = Some(PretendSpools::default());
        server
    }

    pub fn with_lights(job: &str) -> Self {
        let server = Self::start("ready", job);

        server.printer.lock().lights = Some(PretendLights::default());
        server
    }

    pub fn change_the_lights(&self, change: impl FnOnce(&mut Value)) {
        let status = {
            let mut printer = self.printer.lock();

            let lights = printer.lights.as_mut().unwrap();

            change(&mut lights.status);
            lights.status.clone()
        };

        self.tell("notify_tiller_lights_changed", &json!([status]));
    }

    pub fn follows(&self) -> Value {
        let printer = self.printer.lock();

        printer.lights.as_ref().unwrap().status["strips"][0]["follows"].clone()
    }

    pub fn with_sensors(job: &str) -> Self {
        let server = Self::start("ready", job);

        server.printer.lock().has_sensors = true;
        server
    }

    pub fn with_filament_sensors(klippy: &'static str, job: &str, sensors: &Value) -> Self {
        let server = Self::start(klippy, job);

        server
            .printer
            .lock()
            .status
            .as_object_mut()
            .unwrap()
            .extend(sensors.as_object().unwrap().clone());
        server
    }

    pub fn that_sends_notices() -> Self {
        let server = Self::start("ready", "standby");

        server.printer.lock().notices = Some(PretendNotices::default());
        server
    }

    pub fn says_of_a_check(&self, standing: &str, report: &Value) {
        self.printer.lock().check = Some(json!({
            "standing": standing, "report": report, "reason": null
        }));
    }

    pub fn tells_that_a_file_was_checked(&self, file: &str) {
        self.tell(
            "notify_tiller_file_checked",
            &json!([{"filename": file, "standing": "checked"}]),
        );
    }

    pub fn tells_that_the_settings_changed(&self) {
        self.tell(
            "notify_tiller_settings_changed",
            &json!([{"namespace": "tiller_settings"}]),
        );
    }

    pub fn cut_the_update_short(&self) {
        if let Some(updates) = &mut self.printer.lock().updates {
            updates.were_cut_short = true;
        }
    }

    pub fn change_the_setup(&self, change: impl FnOnce(&mut PretendSetup)) {
        if let Some(setup) = &mut self.printer.lock().setup {
            change(setup);
        }
    }

    pub fn say_that_the_configuration_changed(&self) {
        self.tell(
            "notify_filelist_changed",
            &json!([{
                "action": "modify_file",
                "item": {
                    "root": "config", "path": "printer.cfg", "modified": 1.0, "size": 1,
                    "permissions": "rw"
                }
            }]),
        );
    }

    pub fn klipper_starts_again(&self) {
        self.tell("notify_klippy_disconnected", &json!([]));
        self.tell("notify_klippy_ready", &json!([]));
    }

    pub fn that_shows(cameras: &PretendCameras) -> Self {
        let server = Self::start("ready", "standby");

        server.printer.lock().cameras = Some(cameras.clone());
        server
    }

    pub fn that_records(job: &str) -> Self {
        let server = Self::start("ready", job);

        server.printer.lock().recorder = Some(Recorder::default());
        server
    }

    pub fn settings_of_the_timelapse(&self) -> Value {
        let printer = self.printer.lock();

        printer.recorder.as_ref().unwrap().settings().clone()
    }

    pub fn lined_up(&self) -> Vec<String> {
        let printer = self.printer.lock();

        printer.queue.as_ref().map_or_else(Vec::new, LinedUp::files)
    }

    pub fn line_up_without_a_word(&self, file: &str) {
        if let Some(queue) = &mut self.printer.lock().queue {
            queue.add(file);
        }
    }

    pub fn line_up(&self, file: &str) {
        self.line_up_without_a_word(file);

        let printer = self.printer.lock();

        if let Some(queue) = &printer.queue {
            self.news.send(queue.change().to_string()).unwrap();
        }
    }

    pub fn kept_in(&self, namespace: &str) -> Value {
        self.printer.lock().database[namespace].clone()
    }

    pub fn keep_in(&self, namespace: &str, kept: Value) {
        self.printer.lock().database[namespace] = kept;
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

    pub fn has_another_network_card(&self) {
        self.printer.lock().network_card = "dc:a6:32:00:00:09";
    }

    pub fn force_logins(&self) {
        self.printer.lock().forces_logins = true;
    }

    pub fn tokens_spent_on_pictures(&self) -> usize {
        self.printer.lock().spent
    }

    pub fn pictures_refused(&self) -> usize {
        self.printer.lock().refused_pictures
    }

    pub fn is_served_under(&self, host: &'static str) {
        self.printer.lock().host = Some(host);
    }

    pub fn sign_everybody_out(&self) {
        self.printer.lock().sign_ins += 1;
    }

    pub fn address(&self) -> Address {
        format!("127.0.0.1:{}", self.port.number).parse().unwrap()
    }

    pub fn connections(&self) -> usize {
        self.news.receiver_count()
    }

    pub fn heard_in_all(&self) -> usize {
        self.printer.lock().heard.len()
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

    pub fn everything_heard(&self) -> Vec<String> {
        self.printer.lock().heard.clone()
    }

    pub fn with_packing(&self, mode: PackMode) {
        self.printer.lock().pack_mode = Some(mode);
    }

    pub fn keep(&self, path: &str, text: &str) {
        self.printer
            .lock()
            .files
            .insert(path.to_owned(), text.to_owned());
    }

    pub fn kept(&self, path: &str) -> Option<String> {
        self.printer.lock().files.get(path).cloned()
    }

    pub fn change_the_files(&self) {
        self.printer.lock().changed_at += 1.0;
    }

    pub fn refuse_scripts(&self, words: &'static str) {
        self.refuse("printer.gcode.script", words);
    }

    pub fn refuse(&self, method: &'static str, words: &'static str) {
        self.printer.lock().refusal = Some((method, words));
    }

    pub fn lose_the_answer(&self, method: &'static str) {
        self.printer.lock().lose_answer = Some(method);
    }

    pub fn stop_refusing(&self) {
        self.printer.lock().refusal = None;
    }

    pub fn report(&self, status: &Value) {
        self.tell("notify_status_update", &json!([status, 2.0]));
    }

    pub fn tell(&self, method: &str, params: &Value) {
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
            running.shutdown_timeout(UNTIL_NOBODY_LISTENS);
        }
    }

    pub fn come_back(&mut self) {
        let runtime = Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .unwrap();
        let listener = runtime
            .block_on(TcpListener::bind(("127.0.0.1", self.port.number)))
            .unwrap();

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

async fn is_about_a_file(stream: &TcpStream) -> bool {
    let mut start = [0; FILE_ASKED_FOR.len()];

    stream.peek(&mut start).await.is_ok()
        && [FILE_ASKED_FOR, PACKED_ASKED_FOR, FILE_HANDED_OVER].contains(&&start[..])
}

async fn serve_a_file(mut stream: TcpStream, printer: Arc<Mutex<Printer>>) {
    let _the_app_may_be_gone = async {
        let mut asked = Vec::new();

        while !asked.ends_with(b"\r\n\r\n") {
            asked.push(stream.read_u8().await?);
        }

        let head = String::from_utf8_lossy(&asked).into_owned();
        let target = head.split_whitespace().nth(1).unwrap_or_default();

        if target.starts_with("/tiller/files/packed/") {
            return serve_packed(&mut stream, &printer).await;
        }

        let path = Some(target)
            .and_then(|path| path.strip_prefix("/server/files/"))
            .and_then(|path| path.split('?').next())
            .map_or_default(|path| percent_decode_str(path).decode_utf8_lossy());

        let answer = if path == UPLOAD {
            let length = head
                .lines()
                .find_map(|line| line.strip_prefix("Content-Length: "))
                .and_then(|length| length.parse().ok())
                .unwrap_or_default();
            let mut body = vec![0; length];

            stream.read_exact(&mut body).await?;
            printer
                .lock()
                .take_an_upload(&String::from_utf8_lossy(&body))
                .to_string()
                .into_bytes()
        } else if path.starts_with(FOLDER_OF_PICTURES) {
            if !printer.lock().lets_a_picture_out(target) {
                stream
                    .write_all(b"HTTP/1.0 401 Unauthorized\r\nContent-Length: 0\r\n\r\n")
                    .await?;
                return stream.shutdown().await;
            }

            PICTURE.to_vec()
        } else {
            printer
                .lock()
                .files
                .get(path.as_ref())
                .cloned()
                .unwrap_or_default()
                .into_bytes()
        };
        let head = format!(
            "HTTP/1.0 200 OK\r\nContent-Length: {}\r\n\r\n",
            answer.len()
        );

        stream.write_all(head.as_bytes()).await?;
        stream.write_all(&answer).await?;
        stream.shutdown().await
    }
    .await;
}

async fn talk(
    stream: TcpStream,
    printer: Arc<Mutex<Printer>>,
    mut news: broadcast::Receiver<String>,
) {
    if let Some(target) = target_of(&stream).await {
        let cameras = {
            let mut printer = printer.lock();

            let is_let_in = printer.lets_a_picture_out(&target);

            printer.cameras.clone().filter(|_| is_let_in)
        };

        if let Some(cameras) = cameras {
            cameras.show(stream, target).await;
        }

        return;
    }

    if let Some(target) = target_of_a_signal(&stream).await {
        let cameras = {
            let mut printer = printer.lock();

            let is_let_in = printer.lets_a_picture_out(&target);

            printer.cameras.clone().filter(|_| is_let_in)
        };

        if let Some(cameras) = cameras {
            cameras.pass_on(stream).await;
        }

        return;
    }

    if is_about_a_file(&stream).await {
        serve_a_file(stream, printer).await;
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

                    let mut printer = printer.lock();
                    let answer = printer.answer_at_the_door(&mut visitor, &request);

                    if printer.lose_answer.is_some_and(|method| request["method"] == method) {
                        printer.lose_answer = None;
                        return;
                    }

                    answer.to_string()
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

async fn serve_packed(
    stream: &mut TcpStream,
    printer: &Arc<Mutex<Printer>>,
) -> std::io::Result<()> {
    let (mode, bytes) = {
        let printer = printer.lock();
        let mode = printer.pack_mode.unwrap_or(PackMode::Whole);

        (mode, build_zip(&printer.files, &printer.packed_items))
    };

    match mode {
        PackMode::Busy => {
            let body = json!({
                "error": {
                    "code": 503,
                    "message": "too many archives are being made at once, try again shortly"
                }
            })
            .to_string();
            let head = format!(
                "HTTP/1.1 503 Service Unavailable\r\nContent-Type: application/json\r\n\
                 Content-Length: {}\r\n\r\n",
                body.len()
            );

            stream.write_all(head.as_bytes()).await?;
            stream.write_all(body.as_bytes()).await?;
            stream.shutdown().await
        }

        PackMode::Whole | PackMode::NotFound => {
            let split = bytes.len() / 2;
            let first = &bytes[..split];
            let second = &bytes[split..];

            stream
                .write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Type: application/zip\r\n\
                      Transfer-Encoding: chunked\r\n\r\n",
                )
                .await?;
            write_chunk(stream, first).await?;
            write_chunk(stream, second).await?;
            stream.write_all(b"0\r\n\r\n").await?;
            stream.shutdown().await
        }

        PackMode::BreaksOff => {
            let split = (bytes.len() / 2).max(1);

            stream
                .write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Type: application/zip\r\n\
                      Transfer-Encoding: chunked\r\n\r\n",
                )
                .await?;
            write_chunk(stream, &bytes[..split]).await?;
            stream.shutdown().await
        }

        PackMode::Stalls => {
            let split = (bytes.len() / 2).max(1);

            stream
                .write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Type: application/zip\r\n\
                      Transfer-Encoding: chunked\r\n\r\n",
                )
                .await?;
            write_chunk(stream, &bytes[..split]).await?;
            stream.flush().await?;

            let mut waiting = [0; 1];

            let _client_stops = stream.read(&mut waiting).await;
            Ok(())
        }
    }
}

async fn write_chunk(stream: &mut TcpStream, bytes: &[u8]) -> std::io::Result<()> {
    if bytes.is_empty() {
        return Ok(());
    }

    let head = format!("{:x}\r\n", bytes.len());

    stream.write_all(head.as_bytes()).await?;
    stream.write_all(bytes).await?;
    stream.write_all(b"\r\n").await
}

fn build_zip(files: &BTreeMap<String, String>, items: &[String]) -> Vec<u8> {
    let mut cursor = Cursor::new(Vec::new());

    let mut writer = zip::ZipWriter::new(&mut cursor);
    let options =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);

    for (path, text) in files {
        let wanted = items.iter().any(|item| {
            path == item
                || path
                    .strip_prefix(item)
                    .is_some_and(|rest| rest.starts_with('/'))
        });

        if wanted {
            writer.start_file(path, options).unwrap();
            writer.write_all(text.as_bytes()).unwrap();
        }
    }

    writer.finish().unwrap();
    cursor.into_inner()
}
