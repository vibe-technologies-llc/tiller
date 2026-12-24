mod configuration;
mod other_names;
mod saving;
mod trying;
mod typing;

use std::{collections::BTreeMap, sync::Arc, time::Duration};

use serde_json::{Value, json};
use tiller_client::{
    Editor, EditorErrand, EditorKnowledge, EditorRoom, EditorTask, FilePath, Session,
    SessionOptions, ShownRow, Subject, ViewerError,
};
use tiller_protocol::{Request, calls::server::ClientKind};

const NOW: Duration = Duration::from_hours(500_000);
const PLATE: &str = "gcodes/plates/cube.gcode";
const CUBE: &str = "\
;FLAVOR:Klipper
M140 S60
M109 S210
G28
G1 X10 Y10 Z0.2 F3000
;TYPE:Outer wall
G1 X20 E1
TURN_OFF_HEATERS
";

struct Pretend {
    modified: f64,
    bytes: Vec<u8>,
}

enum TryOut {
    ComesOutAs(Value),
    IsUnknown,
    SaysNothing,
}

struct Desk {
    session: Session,
    editor: Editor,
    files: BTreeMap<String, Pretend>,
    now: Duration,
    status: Value,
    answers_directories: bool,
    permissions: &'static str,
    adds_on_arrival: &'static [u8],
    refuses_uploads: Option<(u16, &'static str)>,
    in_pieces_of: usize,
    uploads: usize,
    components: Vec<&'static str>,
    try_out: TryOut,
    tried: Vec<(u64, Value)>,
}

fn path(text: &str) -> FilePath {
    FilePath::parse(text).unwrap()
}

fn status() -> Value {
    json!({
        "print_stats": {"state": "standby", "filename": ""},
        "configfile": {"settings": {
            "printer": {"kinematics": "cartesian", "max_velocity": 300.0, "max_accel": 3000.0},
            "stepper_x": {"position_min": 0.0, "position_max": 250.0},
            "stepper_y": {"position_min": 0.0, "position_max": 210.0},
            "stepper_z": {"position_min": -3.0, "position_max": 200.0},
            "extruder": {
                "nozzle_diameter": 0.4,
                "filament_diameter": 1.75,
                "min_temp": 5.0,
                "max_temp": 280.0,
                "min_extrude_temp": 170.0
            },
            "heater_bed": {"min_temp": 0.0, "max_temp": 110.0},
            "gcode_macro load_filament": {
                "gcode": "G1 E{params.LENGTH|default(50)}",
                "description": "Draws filament in until it comes out"
            }
        }},
        "gcode_macro load_filament": {}
    })
}

fn tried(rendering: &Value) -> Value {
    json!({
        "rendering": rendering,
        "report": {
            "findings": [],
            "left_out": 0,
            "lines": 0,
            "bytes": 0,
            "lines_too_long": 0,
            "is_complete": true,
            "knows_the_printer": true,
            "looked_at": [],
            "not_followed": [],
            "summary": ""
        }
    })
}

impl Desk {
    fn with(files: &[(&str, &str)]) -> Self {
        let files = files
            .iter()
            .map(|(name, text)| {
                let pretend = Pretend {
                    modified: 1000.0,
                    bytes: text.as_bytes().to_vec(),
                };

                ((*name).to_owned(), pretend)
            })
            .collect();

        let mut desk = Self {
            session: Session::new(SessionOptions::new("test", "1", ClientKind::Other)),
            editor: Editor::within(EditorRoom::Computer),
            files,
            now: NOW,
            status: status(),
            answers_directories: true,
            permissions: "rw",
            adds_on_arrival: b"",
            refuses_uploads: None,
            in_pieces_of: 7,
            uploads: 0,
            components: Vec::new(),
            try_out: TryOut::IsUnknown,
            tried: Vec::new(),
        };

        desk.session.opened(NOW);
        desk.converse();
        desk.editor
            .knows(Arc::new(EditorKnowledge::of(&desk.session)));
        desk.editor.has_room_for(20.0);
        desk
    }

    fn opened(text: &str) -> Self {
        let mut desk = Self::with(&[(PLATE, text)]);

        desk.open(Subject::of_a_file(&path(PLATE)).unwrap());

        assert!(desk.editor.is_open());

        desk
    }

    fn open(&mut self, subject: Subject) {
        self.editor.open(&self.session, subject);
        self.work();
    }

    fn directory(&self, folder: &str) -> Value {
        let below: Vec<_> = self
            .files
            .iter()
            .filter_map(|(name, file)| Some((name.strip_prefix(&format!("{folder}/"))?, file)))
            .collect();

        let files: Vec<_> = below
            .iter()
            .filter(|(name, _)| !name.contains('/'))
            .map(|(name, file)| {
                json!({
                    "filename": name,
                    "modified": file.modified,
                    "size": file.bytes.len(),
                    "permissions": self.permissions
                })
            })
            .collect();
        let mut folders: Vec<_> = below
            .iter()
            .filter_map(|(name, _)| Some(name.split_once('/')?.0))
            .collect();

        folders.dedup();

        let folders: Vec<_> = folders
            .into_iter()
            .map(|name| json!({"dirname": name, "modified": 1.0, "size": 0, "permissions": "rw"}))
            .collect();

        json!({
            "dirs": folders,
            "files": files,
            "disk_usage": {"total": 1000, "used": 10, "free": 990},
            "root_info": {"name": "gcodes", "permissions": "rw"}
        })
    }

    fn converse(&mut self) {
        while let Some(frame) = self.session.next_frame() {
            let request: Request = serde_json::from_str(&frame).unwrap();

            let result = match request.method.as_str() {
                "server.info" => json!({
                    "klippy_connected": true,
                    "klippy_state": "ready",
                    "moonraker_version": "v0.9.3",
                    "components": self.components
                }),

                "tiller.macros.try_out" => {
                    let params = serde_json::to_value(&request.params).unwrap();
                    let id = serde_json::to_value(&request.id).unwrap().as_u64().unwrap();

                    self.tried.push((id, params));

                    match &self.try_out {
                        TryOut::ComesOutAs(rendering) => tried(rendering),
                        TryOut::SaysNothing => continue,

                        TryOut::IsUnknown => {
                            self.hear(&json!({
                                "jsonrpc": "2.0",
                                "id": id,
                                "error": {"code": -32601, "message": "Method not found"}
                            }));
                            continue;
                        }
                    }
                }

                "printer.info" => json!({"state": "ready", "state_message": ""}),

                "printer.objects.list" => {
                    json!({"objects": self.status.as_object().unwrap().keys().collect::<Vec<_>>()})
                }

                "printer.objects.subscribe" => json!({"eventtime": 1.0, "status": self.status}),
                "server.temperature_store" => json!({}),
                "server.gcode_store" => json!({"gcode_store": []}),

                "server.files.get_directory" if !self.answers_directories => continue,

                "server.files.get_directory" => {
                    let params = serde_json::to_value(&request.params).unwrap();

                    self.directory(params["path"].as_str().unwrap())
                }

                _ => json!("ok"),
            };

            self.hear(&json!({"jsonrpc": "2.0", "id": request.id, "result": result}));
        }
    }

    fn hear(&mut self, message: &Value) {
        self.session
            .received(self.now, &message.to_string())
            .unwrap();
    }

    fn report(&mut self, status: &Value) {
        self.hear(&json!({
            "jsonrpc": "2.0",
            "method": "notify_status_update",
            "params": [status, 2.0]
        }));
    }

    fn work(&mut self) {
        loop {
            let work = self.editor.go_on(&mut self.session, self.now);
            let had_nothing_to_do = work.tasks.is_empty() && !self.session.has_unsent();

            for task in work.tasks {
                self.carry_out(task);
            }

            self.converse();

            if had_nothing_to_do {
                break;
            }
        }
    }

    fn rest(&mut self) {
        while let Some(again_at) = self.editor.go_on(&mut self.session, self.now).again_at {
            self.now = again_at;
            self.work();
        }
    }

    fn carry_out(&mut self, task: EditorTask) {
        match task {
            EditorTask::Work(errand) => self.run(&errand),

            EditorTask::Fetch(fetch) => match self.files.get(fetch.path.as_str()) {
                None => self.editor.fetched(fetch.id, Err(ViewerError::Gone)),

                Some(file) => {
                    for piece in file.bytes.chunks(self.in_pieces_of) {
                        self.editor.arrived(fetch.id, piece);
                    }

                    self.editor.fetched(fetch.id, Ok(()));
                }
            },

            EditorTask::Send(sending) => {
                self.uploads += 1;

                if let Some((status, words)) = self.refuses_uploads {
                    let body = json!({"error": {"code": status, "message": words}});

                    self.editor
                        .sent(sending.id, status, body.to_string().as_bytes());
                    return;
                }

                let [(_, root), (_, folder)] = sending.fields();

                let name = [root.as_str(), &folder, sending.name()]
                    .into_iter()
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>()
                    .join("/");

                let mut bytes = sending.pieces().collect::<Vec<_>>().concat();

                self.editor.has_sent(sending.id, bytes.len() as u64);
                bytes.extend_from_slice(self.adds_on_arrival);

                let modified = 2000.0 + f64::from(u32::try_from(self.uploads).unwrap());
                let answer = json!({
                    "item": {
                        "root": root,
                        "path": name.split_once('/').unwrap().1,
                        "modified": modified,
                        "size": bytes.len(),
                        "permissions": "rw"
                    },
                    "print_started": false,
                    "print_queued": false,
                    "action": "create_file"
                });

                self.files.insert(name, Pretend { modified, bytes });
                self.editor
                    .sent(sending.id, 201, answer.to_string().as_bytes());
            }
        }
    }

    fn run(&mut self, errand: &EditorErrand) {
        let mut run = errand.begin();

        while run.go_on() {}

        if let Some(done) = run.finish() {
            self.editor.took(done);
        }
    }

    fn somebody_else_writes(&mut self, name: &str, text: &str) {
        self.files.insert(
            name.to_owned(),
            Pretend {
                modified: 1500.0,
                bytes: text.as_bytes().to_vec(),
            },
        );
    }

    fn on_the_printer(&self, name: &str) -> String {
        String::from_utf8(self.files[name].bytes.clone()).unwrap()
    }

    fn text(&self) -> String {
        let text = self.editor.text();

        String::from_utf8(text.pieces(0..text.len()).collect::<Vec<_>>().concat()).unwrap()
    }

    fn row(&mut self, number: usize) -> ShownRow {
        self.editor
            .rows()
            .into_iter()
            .find(|row| row.number == number)
            .unwrap()
    }

    fn mistakes(&self) -> Vec<(Option<usize>, String)> {
        self.editor
            .mistakes()
            .into_iter()
            .map(|mistake| (mistake.line, mistake.title))
            .collect()
    }

    fn says(&self) -> String {
        self.editor
            .saving(self.now)
            .map_or_else(String::new, |saving| saving.words)
    }
}
