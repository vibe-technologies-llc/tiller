use std::{collections::BTreeMap, f64::consts::PI, sync::Arc, time::Duration};

use axum::{
    Json, Router,
    extract::{
        Path, State, WebSocketUpgrade,
        ws::{Message, WebSocket, rejection::WebSocketUpgradeRejection},
    },
    http::{StatusCode, Uri},
    response::{IntoResponse as _, Redirect, Response},
    routing::{get, put},
};
use parking_lot::Mutex;
use serde_json::{Value, json};
use tokio::{
    sync::{broadcast, watch},
    task::JoinHandle,
    time::{sleep, timeout},
};

use crate::{files::printer::PATIENCE, held_port::HeldPort};

const GRAMS_OF_A_MILLIMETRE: f64 = 1.24 * PI * 0.875 * 0.875 / 1000.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mood {
    #[default]
    Well,
    LosesAnswers,
    TakesNothing,
    Fails,
}

#[derive(Default)]
struct Kept {
    grams: BTreeMap<i64, f64>,
    mood: Mood,
    asked: Vec<String>,
}

#[derive(Clone)]
struct Shared {
    kept: Arc<Mutex<Kept>>,
    events: broadcast::Sender<String>,
    is_there: watch::Sender<bool>,
}

pub struct PretendSpoolman {
    port: HeldPort,
    shared: Shared,
    serving: Option<JoinHandle<()>>,
}

impl PretendSpoolman {
    pub fn away() -> Self {
        let grams = BTreeMap::from([(1, 120.5), (2, 0.0), (3, 7.25)]);

        Self {
            port: HeldPort::take(),
            shared: Shared {
                kept: Arc::new(Mutex::new(Kept {
                    grams,
                    ..Kept::default()
                })),
                events: broadcast::channel(16).0,
                is_there: watch::Sender::new(false),
            },
            serving: None,
        }
    }

    pub fn there() -> Self {
        let mut spoolman = Self::away();

        spoolman.comes();
        spoolman
    }

    pub fn address(&self) -> String {
        format!("127.0.0.1:{}", self.port.number)
    }

    pub fn comes(&mut self) {
        let listener = self.port.listen();
        let shared = self.shared.clone();

        self.shared.is_there.send_replace(true);

        let router = Router::new()
            .route("/api/v1/spool", get(all_or_events))
            .route("/api/v1/spool/{id}", get(one))
            .route("/api/v1/spool/{id}/use", put(use_length))
            .route(
                "/api/v1/elsewhere",
                get(|| async { Redirect::temporary("/admin") }),
            )
            .route("/api/v1/export", get(|| async { "id,name" }))
            .fallback(|| async { (StatusCode::NOT_FOUND, Json(json!({"detail": "Not Found"}))) })
            .with_state(self.shared.clone());

        self.serving = Some(tokio::spawn(async move {
            let serving = axum::serve(listener, router).with_graceful_shutdown(async move {
                shared.is_gone().await;
            });

            serving.await.unwrap();
        }));
    }

    pub async fn goes_away(&mut self) {
        self.shared.is_there.send_replace(false);
        timeout(PATIENCE, self.serving.take().unwrap())
            .await
            .unwrap()
            .unwrap();
    }

    pub fn is_in_the_mood(&self, mood: Mood) {
        self.shared.kept.lock().mood = mood;
    }

    pub fn loses(&self, spool: i64) {
        self.shared.kept.lock().grams.remove(&spool);
    }

    pub fn deletes(&self, spool: i64) {
        self.loses(spool);
        self.shared.tells("deleted", spool);
    }

    pub fn used(&self, spool: i64) -> f64 {
        self.shared.kept.lock().grams[&spool] / GRAMS_OF_A_MILLIMETRE
    }

    pub fn asked(&self) -> Vec<String> {
        self.shared.kept.lock().asked.clone()
    }

    pub async fn has_taken(&self, spool: i64, before: f64, length: f64) {
        self.reaches(&format!("{length} mm off spool {spool}"), || {
            (self.used(spool) - before - length).abs() < 0.05
        })
        .await;
    }

    pub async fn reaches(&self, what: &str, holds: impl Fn() -> bool) {
        let reached = timeout(PATIENCE, async {
            while !holds() {
                sleep(Duration::from_millis(5)).await;
            }
        });

        let is_reached = reached.await.is_ok();
        let kept = self.shared.kept.lock();

        assert!(
            is_reached,
            "spoolman never saw {what}: {:?}, {:#?}",
            kept.grams, kept.asked
        );
    }
}

impl Shared {
    fn tells(&self, kind: &str, spool: i64) {
        let event = json!({
            "type": kind,
            "resource": "spool",
            "date": "2026-01-01T00:00:00Z",
            "payload": {"id": spool}
        });

        let _nobody_listens = self.events.send(event.to_string());
    }

    fn spool(&self, spool: i64) -> Response {
        match self.kept.lock().grams.get(&spool) {
            Some(grams) => Json(described(spool, *grams)).into_response(),

            None => (
                StatusCode::NOT_FOUND,
                Json(json!({"message": format!("No spool with ID {spool} found.")})),
            )
                .into_response(),
        }
    }

    async fn is_gone(&self) {
        let mut is_there = self.is_there.subscribe();

        while *is_there.borrow_and_update() {
            is_there.changed().await.unwrap();
        }
    }

    async fn never_answers(&self) -> Response {
        self.is_gone().await;

        StatusCode::SERVICE_UNAVAILABLE.into_response()
    }
}

fn described(spool: i64, grams: f64) -> Value {
    json!({
        "id": spool,
        "registered": "2026-01-01T00:00:00Z",
        "filament": {"id": 1, "density": 1.24, "diameter": 1.75},
        "used_weight": grams,
        "used_length": grams / GRAMS_OF_A_MILLIMETRE,
        "archived": false
    })
}

async fn all_or_events(
    State(shared): State<Shared>,
    upgrade: Result<WebSocketUpgrade, WebSocketUpgradeRejection>,
) -> Response {
    if let Ok(upgrade) = upgrade {
        return upgrade.on_upgrade(async move |socket| tell_of_events(shared, socket).await);
    }

    let spools = shared
        .kept
        .lock()
        .grams
        .iter()
        .map(|(spool, grams)| described(*spool, *grams))
        .collect::<Vec<_>>();
    let count = spools.len().to_string();

    ([("x-total-count", count)], Json(spools)).into_response()
}

async fn tell_of_events(shared: Shared, mut socket: WebSocket) {
    let mut events = shared.events.subscribe();

    loop {
        tokio::select! {
            () = shared.is_gone() => return,

            event = events.recv() => {
                if socket.send(Message::text(event.unwrap())).await.is_err() {
                    return;
                }
            }

            message = socket.recv() => {
                if !matches!(message, Some(Ok(_))) {
                    return;
                }
            }
        }
    }
}

async fn one(State(shared): State<Shared>, uri: Uri, Path(spool): Path<i64>) -> Response {
    shared.kept.lock().asked.push(format!("GET {uri}"));
    shared.spool(spool)
}

async fn use_length(
    State(shared): State<Shared>,
    uri: Uri,
    Path(spool): Path<i64>,
    Json(body): Json<Value>,
) -> Response {
    let length = body["use_length"].as_f64().unwrap();
    let mood = shared.kept.lock().mood;

    shared
        .kept
        .lock()
        .asked
        .push(format!("PUT {uri} {length} {mood:?}"));

    if mood != Mood::TakesNothing
        && mood != Mood::Fails
        && let Some(grams) = shared.kept.lock().grams.get_mut(&spool)
    {
        *grams += length * GRAMS_OF_A_MILLIMETRE;
    }

    match mood {
        Mood::Well => {
            shared.tells("updated", spool);
            shared.spool(spool)
        }

        Mood::LosesAnswers | Mood::TakesNothing => shared.never_answers().await,

        Mood::Fails => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({"message": "Internal Server Error"})),
        )
            .into_response(),
    }
}
