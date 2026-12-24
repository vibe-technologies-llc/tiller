use std::{fs, path::PathBuf, time::Duration};

use serde_json::{Map, Value, json};
use tempfile::TempDir;
use tiller_firmware::{FirmwareError, Snapshot};
use tiller_klippy::{Call, Klippy};
use tiller_protocol::{KlippyState, StatusTree, calls::printer::ObjectSelection};
use tiller_sim::{Arrival, Simulator};

pub const LONG_PRINT: &str = "G28\nG1 X200 F300\nG1 X0\nG1 X200\nG1 X0\n";

const LONGEST_RESTART: Duration = Duration::from_secs(300);

pub struct Place {
    folder: TempDir,
}

impl Place {
    pub fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();

        fs::create_dir(folder.path().join("gcodes")).unwrap();

        Self { folder }
    }

    pub fn socket(&self) -> PathBuf {
        self.folder.path().join("klippy.sock")
    }

    pub fn start_klipper(&self, arrival: Arrival) -> Simulator {
        Simulator::start(self.socket(), self.folder.path().join("gcodes"), arrival).unwrap()
    }

    pub fn write_gcode(&self, name: &str, gcode: &str) {
        fs::write(self.folder.path().join("gcodes").join(name), gcode).unwrap();
    }
}

pub struct Bench {
    pub simulator: Simulator,
    pub klippy: Klippy,
    pub place: Place,
}

impl Bench {
    pub fn start(arrival: Arrival) -> Self {
        let place = Place::new();

        Self {
            simulator: place.start_klipper(arrival),
            klippy: Klippy::start(place.socket()),
            place,
        }
    }

    pub async fn ready() -> Self {
        let bench = Self::start(Arrival::Ready);

        reaches(&bench.klippy, KlippyState::Ready).await;
        bench
    }

    pub fn advance(&self, seconds: f64) {
        self.simulator
            .advance(Duration::from_secs_f64(seconds))
            .unwrap();
    }

    pub async fn restart(&self) {
        let restarting = run(&self.klippy, "FIRMWARE_RESTART");

        self.settle().await;

        let has_left = self
            .simulator
            .advance_until(LONGEST_RESTART, StatusTree::is_empty)
            .unwrap();

        assert!(has_left);

        restarting.await.unwrap();
        reaches(&self.klippy, KlippyState::Disconnected).await;
        self.advance(1.0);
        reaches(&self.klippy, KlippyState::Startup).await;
        self.advance(2.0);
        reaches(&self.klippy, KlippyState::Ready).await;
    }

    pub async fn sees(&self, holds: impl Fn(&StatusTree) -> bool) {
        until(&self.klippy, |snapshot| holds(&snapshot.status)).await;
    }

    pub async fn settle_after_reconnecting(&self) {
        reaches(&self.klippy, KlippyState::Ready).await;
        self.settle().await;
    }

    pub async fn settle(&self) {
        call(&self.klippy, "info", &json!({})).await.unwrap();
    }
}

pub async fn until(klippy: &Klippy, holds: impl Fn(&Snapshot) -> bool) {
    klippy.watch().wait_for(holds).await.unwrap();
}

pub async fn reaches(klippy: &Klippy, state: KlippyState) {
    until(klippy, |snapshot| snapshot.state == state).await;
}

pub fn call(klippy: &Klippy, method: &str, params: &Value) -> Call {
    klippy.call(method, params.as_object().unwrap_or(&Map::new()))
}

pub fn run(klippy: &Klippy, script: &str) -> Call {
    call(klippy, "gcode/script", &json!({"script": script}))
}

pub fn objects(selection: Value) -> ObjectSelection {
    serde_json::from_value(selection).unwrap()
}

pub fn status(value: Value) -> StatusTree {
    serde_json::from_value(value).unwrap()
}

pub fn refusal(reply: Result<Value, FirmwareError>) -> String {
    match reply {
        Err(FirmwareError::Refused { message }) => message,
        other => panic!("{other:?} is no refusal"),
    }
}
