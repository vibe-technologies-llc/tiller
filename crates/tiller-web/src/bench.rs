use std::collections::HashMap;

use leptos::prelude::*;
use serde_json::{Value, json};
use tiller_client::{Session, SessionOptions};
use tiller_protocol::{Request, calls::server::ClientKind};

use crate::{
    browser::since_the_epoch,
    link::{Link, for_another_printer, options_of_the_page},
};

pub struct Bench {
    pub link: Link,
    status: Value,
    server: Value,
    answers: HashMap<&'static str, Value>,
    _owner: Owner,
}

impl Bench {
    pub fn with(status: Value) -> Self {
        Self::beside(
            json!({"klippy_connected": true, "klippy_state": "ready"}),
            status,
        )
    }

    pub fn watching(status: Value) -> Self {
        let (options, _) = for_another_printer();

        Self::opened(
            options,
            json!({"klippy_connected":true, "klippy_state":"ready"}),
            status,
            HashMap::new(),
        )
    }

    pub fn beside_tillerd(status: Value) -> Self {
        let server = json!({
            "klippy_connected": true,
            "klippy_state": "ready",
            "moonraker_version": "v0.9.3",
            "components": ["history", "tiller"]
        });

        Self::beside(server, status)
    }

    pub fn beside(server: Value, status: Value) -> Self {
        Self::opened(session_options(), server, status, HashMap::new())
    }

    pub fn before_the_server_answers() -> Self {
        let owner = Owner::new();

        owner.set();

        Self {
            link: Link::over(Session::new(options_of_the_page())),
            status: Value::Null,
            server: Value::Null,
            answers: HashMap::new(),
            _owner: owner,
        }
    }

    pub fn keeping(settings: &Value, status: Value) -> Self {
        let mut options = session_options();

        options.reads_the_settings = true;

        Self::opened(
            options,
            json!({"klippy_connected": true, "klippy_state": "ready"}),
            status,
            HashMap::from([("server.database.get_item", kept(settings))]),
        )
    }

    fn opened(
        options: SessionOptions,
        server: Value,
        status: Value,
        answers: HashMap<&'static str, Value>,
    ) -> Self {
        let owner = Owner::new();

        owner.set();

        let link = Link::over(Session::new(options));
        let bench = Self {
            link,
            status,
            server,
            answers,
            _owner: owner,
        };

        link.change(|session| session.opened(since_the_epoch()));
        bench.answer_everything();

        bench
    }

    pub fn answers(&mut self, method: &'static str, result: Value) {
        self.answers.insert(method, result);
    }

    pub fn answer_everything(&self) -> Vec<(String, Value)> {
        let mut asked = Vec::new();

        while let Some(frame) = self.link.change(Session::next_frame) {
            let request: Request = serde_json::from_str(&frame).unwrap();
            let sent: Value = serde_json::from_str(&frame).unwrap();
            let result = match request.method.as_str() {
                "server.info" => self.server.clone(),
                "printer.info" => json!({"state": "ready", "state_message": ""}),

                "printer.objects.list" => {
                    json!({"objects": self.status.as_object().unwrap().keys().collect::<Vec<_>>()})
                }

                "printer.objects.subscribe" => json!({"eventtime": 1.0, "status": self.status}),
                "server.temperature_store" => json!({}),
                "server.gcode_store" => json!({"gcode_store": []}),
                method => self.answers.get(method).cloned().unwrap_or_else(|| {
                    if method == "server.files.metadata" {
                        json!({"filename": "benchy.gcode"})
                    } else {
                        json!("ok")
                    }
                }),
            };

            asked.push((request.method.clone(), sent["params"].clone()));
            self.hear(&json!({"jsonrpc": "2.0", "id": request.id, "result": result}));
        }

        asked
    }

    pub fn report(&self, status: &Value) {
        self.hear(&json!({
            "jsonrpc": "2.0",
            "method": "notify_status_update",
            "params": [status, 2.0]
        }));
    }

    pub fn hear(&self, message: &Value) {
        self.link.change(|session| {
            session
                .received(since_the_epoch(), &message.to_string())
                .unwrap();
        });
    }
}

pub fn assert_tells_the_share_as_a_figure(html: &str) {
    assert!(!html.contains("progress-done"), "{html}");
    assert_eq!(html.matches("role=\"progressbar\"").count(), 1, "{html}");
    assert!(html.contains("aria-label=\"Print\""), "{html}");
    assert!(html.contains("aria-valuenow=\"25\""), "{html}");
    assert!(html.contains("aria-valuetext=\"25.0 %\""), "{html}");
}

fn session_options() -> SessionOptions {
    SessionOptions::new("test", "1", ClientKind::Web)
}

fn kept(settings: &Value) -> Value {
    json!({"namespace": "tiller_settings", "key": null, "value": settings})
}
