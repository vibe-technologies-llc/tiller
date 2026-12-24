mod opening;
mod painting;
mod printing;

use std::{sync::Arc, time::Duration};

use serde_json::{Value, json};
use tiller_client::{
    DecodedFile, Depth, FilePath, Hue, PaintedArea, Phase, Session, SessionOptions, Viewer,
    ViewerInks, ViewerRoom,
};
use tiller_protocol::{Request, calls::server::ClientKind};

const NOW: Duration = Duration::from_hours(472_210);
const INKS: ViewerInks = ViewerInks {
    paper: Hue(0x0013_1313),
    bed: Hue(0x002e_2e2e),
    below: Hue(0x0040_4040),
    moves: Hue(0x00a3_a3a3),
    nozzle: Hue(0x00ed_eded),
};
const AREA: PaintedArea = PaintedArea {
    width: 800.0,
    height: 800.0,
};
const TWO_LAYERS: &str = "\
G90
M83
;LAYER_CHANGE
G1 X10 Y10 Z0.2 F6000
;TYPE:Outer wall
G1 X110 Y10 E5 F1200
G1 X110 Y110 E5
G1 X10 Y110 E5
G1 X10 Y10 E5
;LAYER_CHANGE
G1 X30 Y60 Z0.4 F6000
;TYPE:Sparse infill
G1 X90 Y60 E5 F4800
";

struct Bench {
    session: Session,
    status: Value,
    size: u64,
}

impl Bench {
    fn live(status: Value) -> Self {
        let mut bench = Self::unopened(status);

        bench.session.opened(NOW);
        bench.session.read_files(&FilePath::gcodes(), Depth::Here);
        bench.converse();

        assert_eq!(bench.session.phase(), Phase::Live);

        bench
    }

    fn unopened(status: Value) -> Self {
        Self {
            session: Session::new(SessionOptions::new("test", "1", ClientKind::Other)),
            status,
            size: TWO_LAYERS.len() as u64,
        }
    }

    fn converse(&mut self) {
        while let Some(frame) = self.session.next_frame() {
            let request: Request = serde_json::from_str(&frame).unwrap();
            let result = match request.method.as_str() {
                "server.info" => json!({"klippy_connected": true, "klippy_state": "ready"}),
                "printer.info" => json!({"state": "ready", "state_message": ""}),

                "printer.objects.list" => {
                    json!({"objects": self.status.as_object().unwrap().keys().collect::<Vec<_>>()})
                }

                "printer.objects.subscribe" => json!({"eventtime": 1.0, "status": self.status}),
                "server.temperature_store" => json!({}),
                "server.gcode_store" => json!({"gcode_store": []}),

                "server.files.roots" => {
                    json!([{"name": "gcodes", "path": "/gcodes", "permissions": "rw"}])
                }

                "server.files.get_directory" => json!({
                    "dirs": [],
                    "files": [{
                        "filename": "two.gcode",
                        "modified": 1_700_000_000.0,
                        "size": self.size,
                        "permissions": "rw"
                    }],
                    "disk_usage": {"total": 1000, "used": 10, "free": 990},
                    "root_info": {"name": "gcodes", "permissions": "rw"}
                }),
                _ => json!("ok"),
            };

            self.hear(&json!({"jsonrpc": "2.0", "id": request.id, "result": result}));
        }
    }

    fn hear(&mut self, message: &Value) {
        self.session.received(NOW, &message.to_string()).unwrap();
    }

    fn report(&mut self, status: &Value) {
        self.hear(&json!({
            "jsonrpc": "2.0",
            "method": "notify_status_update",
            "params": [status, 2.0]
        }));
    }

    fn is_changed_to(&mut self, size: u64) {
        self.size = size;
        self.hear(&json!({
            "jsonrpc": "2.0",
            "method": "notify_filelist_changed",
            "params": [{
                "action": "modify_file",
                "item": {
                    "root": "gcodes",
                    "path": "two.gcode",
                    "modified": 1_700_000_500.0,
                    "size": size,
                    "permissions": "rw"
                }
            }]
        }));
        self.converse();
    }

    fn opened(&self) -> Viewer {
        let mut viewer = Viewer::within(ViewerRoom::Computer);

        viewer.load(&self.session, &two(), NOW);
        viewer.open(&self.session, decoded());
        viewer
    }
}

fn two() -> FilePath {
    FilePath::of_a_gcode("two.gcode").unwrap()
}

fn decoded() -> Arc<DecodedFile> {
    Arc::new(DecodedFile::read_whole(
        TWO_LAYERS.as_bytes(),
        ViewerRoom::Computer,
    ))
}

fn at_rest() -> Value {
    json!({
        "print_stats": {"filename": "", "state": "standby"},
        "virtual_sdcard": {"file_position": 0, "progress": 0.0},
        "toolhead": {
            "axis_minimum": [0.0, 0.0, 0.0, 0.0],
            "axis_maximum": [220.0, 220.0, 250.0, 0.0]
        }
    })
}

fn printing(file: &str, position: usize) -> Value {
    json!({
        "print_stats": {"filename": file, "state": "printing"},
        "virtual_sdcard": {"file_position": position, "progress": 0.1, "is_active": true},
        "toolhead": {
            "axis_minimum": [0.0, 0.0, 0.0, 0.0],
            "axis_maximum": [220.0, 220.0, 250.0, 0.0]
        }
    })
}

fn just_after(words: &str) -> usize {
    TWO_LAYERS.find(words).unwrap() + words.len() + 1
}
