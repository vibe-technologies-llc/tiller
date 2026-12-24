use std::{collections::BTreeMap, f64::consts::PI, net::SocketAddr, sync::Arc};

use axum::{
    Json, Router,
    extract::{
        Path, State, WebSocketUpgrade,
        ws::{WebSocket, rejection::WebSocketUpgradeRejection},
    },
    response::{IntoResponse as _, Response},
    routing::{get, post, put},
};
use parking_lot::Mutex;
use serde_json::{Value, json};
use tiller_config::Config;
use tokio::net::TcpListener;

const GRAMS_OF_A_MILLIMETRE: f64 = 1.24 * PI * 0.875 * 0.875 / 1000.0;

#[derive(Default)]
struct Kept {
    reading: Value,
    letters: Vec<String>,
}

#[derive(Clone)]
pub struct Services {
    pub address: SocketAddr,
    kept: Arc<Mutex<Kept>>,
}

impl Services {
    pub async fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let services = Self {
            address: listener.local_addr().unwrap(),
            kept: Arc::new(Mutex::new(Kept {
                reading: json!({"t": 41.3, "h": 28.5}),
                letters: Vec::new(),
            })),
        };

        let router = Router::new()
            .route("/api/v1/spool", get(all_or_events))
            .route("/api/v1/spool/{id}", get(one))
            .route("/api/v1/spool/{id}/use", put(used))
            .route("/sensor", get(reading))
            .route("/hook/{key}", post(take_a_letter))
            .with_state(services.clone());

        tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });

        services
    }

    pub fn configure(address: SocketAddr, config: &mut Config) {
        let spoolman = json!({"server": address.to_string(), "sync_rate": 0.1});
        let sensor = json!({
            "type": "http",
            "name": "Chamber",
            "url": format!("http://{address}/sensor"),
            "poll_interval": 1,
            "parameters": {
                "temperature": {"path": "t", "units": "°C"},
                "humidity": {"path": "h", "units": "%"}
            }
        });

        config.spoolman = Some(serde_json::from_value(spoolman).unwrap());
        config.sensor.insert(
            "chamber".to_owned(),
            serde_json::from_value(sensor).unwrap(),
        );
    }

    pub fn measures(&self, temperature: f64, humidity: f64) {
        self.kept.lock().reading = json!({"t": temperature, "h": humidity});
    }

    pub fn letters(&self) -> Vec<String> {
        self.kept.lock().letters.clone()
    }
}

fn spool(id: i64) -> Value {
    let names = BTreeMap::from([(1, ("Orange", "ff6600")), (2, ("Black", "000000"))]);
    let (name, colour) = names[&id];

    json!({
        "id": id,
        "registered": "2026-01-01T00:00:00Z",
        "filament": {
            "id": id,
            "name": name,
            "material": "PLA",
            "color_hex": colour,
            "density": 1.24,
            "diameter": 1.75,
            "weight": 1000.0
        },
        "remaining_weight": 250.0,
        "used_weight": 750.0,
        "used_length": 750.0 / GRAMS_OF_A_MILLIMETRE,
        "archived": false
    })
}

async fn all_or_events(upgrade: Result<WebSocketUpgrade, WebSocketUpgradeRejection>) -> Response {
    match upgrade {
        Ok(upgrade) => upgrade.on_upgrade(stay_open),
        Err(_) => ([("x-total-count", "2")], Json([spool(1), spool(2)])).into_response(),
    }
}

async fn stay_open(mut socket: WebSocket) {
    while matches!(socket.recv().await, Some(Ok(_))) {}
}

async fn one(Path(id): Path<i64>) -> Json<Value> {
    Json(spool(id))
}

async fn used(Path(id): Path<i64>) -> Json<Value> {
    Json(spool(id))
}

async fn reading(State(services): State<Services>) -> Json<Value> {
    Json(services.kept.lock().reading.clone())
}

async fn take_a_letter(State(services): State<Services>, body: String) {
    services.kept.lock().letters.push(body);
}
