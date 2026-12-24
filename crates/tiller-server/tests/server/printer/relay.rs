use std::{collections::HashMap, future::pending, net::SocketAddr, sync::Arc, time::Duration};

use parking_lot::Mutex;
use serde_json::{Value, json};
use tokio::{
    io::{AsyncReadExt as _, AsyncWriteExt as _},
    net::{TcpListener, TcpStream},
    time::{sleep, timeout},
};

use crate::printer::bench::PATIENCE;

pub const PASSWORD: &str = "let-the-relay-in";
const CHALLENGE: &str = "Digest qop=\"auth\", realm=\"shellyplus1-a8032ab12345\", \
                         nonce=\"60dc2c61\", algorithm=SHA-256";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Generation {
    First,
    Second,
}

#[derive(Debug)]
struct State {
    is_on: bool,
    is_silent: bool,
    is_deaf: bool,
    generation: Generation,
    asked: Vec<Asked>,
}

#[derive(Clone, Debug)]
pub struct Asked {
    pub line: String,
    pub authorization: String,
    pub body: String,
}

#[derive(Clone)]
pub struct Relay {
    pub address: SocketAddr,
    state: Arc<Mutex<State>>,
}

struct Said {
    status: &'static str,
    challenge: Option<&'static str>,
    body: String,
}

impl Said {
    fn well(body: impl Into<Value>) -> Self {
        Self {
            status: "200 OK",
            challenge: None,
            body: body.into().to_string(),
        }
    }

    fn refused(challenge: Option<&'static str>) -> Self {
        Self {
            status: "401 Unauthorized",
            challenge,
            body: String::new(),
        }
    }
}

impl Relay {
    pub async fn start(is_on: bool) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let relay = Self {
            address: listener.local_addr().unwrap(),
            state: Arc::new(Mutex::new(State {
                is_on,
                is_silent: false,
                is_deaf: false,
                generation: Generation::First,
                asked: Vec::new(),
            })),
        };
        let served = relay.clone();

        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let relay = served.clone();

                tokio::spawn(async move { relay.answer(stream).await });
            }
        });

        relay
    }

    pub fn of_generation(self, generation: Generation) -> Self {
        self.state.lock().generation = generation;
        self
    }

    pub fn is_on(&self) -> bool {
        self.state.lock().is_on
    }

    pub fn is_turned_by_hand(&self, is_on: bool) {
        self.state.lock().is_on = is_on;
    }

    pub fn falls_silent(&self) {
        self.state.lock().is_silent = true;
    }

    pub fn is_stuck(&self) {
        self.state.lock().is_deaf = true;
    }

    pub fn asked(&self) -> Vec<Asked> {
        self.state.lock().asked.clone()
    }

    pub async fn becomes(&self, is_on: bool) {
        let becomes = timeout(PATIENCE, async {
            while self.is_on() != is_on {
                sleep(Duration::from_millis(5)).await;
            }
        });

        assert!(
            becomes.await.is_ok(),
            "it never became {is_on}: {:#?}",
            self.asked()
        );
    }

    async fn answer(&self, mut stream: TcpStream) {
        let mut head = Vec::new();

        while !head.ends_with(b"\r\n\r\n") {
            let Ok(byte) = stream.read_u8().await else {
                return;
            };

            head.push(byte);
        }

        let head = String::from_utf8(head).unwrap();
        let mut lines = head.lines();

        let line = lines.next().unwrap().replace(" HTTP/1.1", "");
        let headers = lines
            .filter_map(|line| line.split_once(": "))
            .map(|(name, value)| (name.to_lowercase(), value.to_owned()))
            .collect::<HashMap<_, _>>();
        let length = headers
            .get("content-length")
            .map_or(0, |length| length.parse().unwrap());
        let mut body = vec![0; length];

        stream.read_exact(&mut body).await.unwrap();

        let asked = Asked {
            line,
            authorization: headers.get("authorization").cloned().unwrap_or_default(),
            body: String::from_utf8(body).unwrap(),
        };
        let is_silent = {
            let mut state = self.state.lock();

            state.asked.push(asked.clone());
            state.is_silent
        };

        if is_silent {
            pending::<()>().await;
        }

        let Said {
            status,
            challenge,
            body,
        } = self.say(&asked);
        let challenge = challenge.map_or_else(String::new, |challenge| {
            format!(
                "www-authenticate: {challenge}
"
            )
        });
        let answer = format!(
            "HTTP/1.1 {status}\r\n{challenge}content-length: {}\r\nconnection: close\r\n\r\n{body}",
            body.len()
        );

        let _ = stream.write_all(answer.as_bytes()).await;
    }

    fn turn(&self, is_on: bool) -> bool {
        let mut state = self.state.lock();

        if !state.is_deaf {
            state.is_on = is_on;
        }

        state.is_on
    }

    fn say(&self, asked: &Asked) -> Said {
        let (method, target) = asked.line.split_once(' ').unwrap();
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        let query = form_urlencoded::parse(query.as_bytes())
            .into_owned()
            .collect::<HashMap<_, _>>();

        match (method, path) {
            ("GET", "/plain/state") => Said::well(u8::from(self.is_on())),
            ("GET", "/plain/on") => Said::well(self.turn(true)),
            ("GET", "/plain/off") => Said::well(self.turn(false)),
            ("GET", "/cm") => self.tasmota(&query),
            ("GET", "/shelly") => Said::well(self.about()),
            ("GET", path) if path.starts_with("/relay/") => self.first_shelly(asked, &query),
            ("GET", path) if path.starts_with("/rpc/") => self.second_shelly(asked, path, &query),
            (_, path) if path.starts_with("/api/") => self.home_assistant(asked, path),
            _ => panic!("nobody answers {asked:?}"),
        }
    }

    fn tasmota(&self, query: &HashMap<String, String>) -> Said {
        if query["user"] != "admin" || query["password"] != PASSWORD {
            return Said::well(json!({"WARNING": "Need user=<username>&password=<password>"}));
        }

        let is_on = match query["cmnd"].as_str() {
            "Power1" => self.is_on(),
            "Power1 on" => self.turn(true),
            "Power1 off" => self.turn(false),
            other => panic!("Tasmota does not know {other}"),
        };

        Said::well(json!({"POWER": if is_on { "ON" } else { "OFF" }}))
    }

    fn about(&self) -> Value {
        match self.state.lock().generation {
            Generation::First => json!({"type": "SHSW-25", "auth": true}),
            Generation::Second => json!({"model": "SNSW-001X16EU", "gen": 2, "auth_en": true}),
        }
    }

    fn first_shelly(&self, asked: &Asked, query: &HashMap<String, String>) -> Said {
        assert_eq!(self.state.lock().generation, Generation::First);

        if asked.authorization != "Basic YWRtaW46bGV0LXRoZS1yZWxheS1pbg==" {
            return Said::refused(None);
        }

        let is_on = match query.get("turn").map(String::as_str) {
            None => self.is_on(),
            Some("on") => self.turn(true),
            Some("off") => self.turn(false),
            other => panic!("a Shelly does not know {other:?}"),
        };

        Said::well(json!({"ison": is_on, "has_timer": false}))
    }

    fn second_shelly(&self, asked: &Asked, path: &str, query: &HashMap<String, String>) -> Said {
        let is_proved = asked.authorization.starts_with("Digest username=\"admin\"")
            && asked.authorization.contains("nonce=\"60dc2c61\"")
            && asked
                .authorization
                .contains(&format!("uri=\"{}\"", &asked.line["GET ".len()..]));

        if !is_proved {
            return Said::refused(Some(CHALLENGE));
        }

        assert_eq!(query["id"], "0");

        match path {
            "/rpc/Switch.GetStatus" => {
                Said::well(json!({"id": 0, "source": "HTTP", "output": self.is_on()}))
            }

            "/rpc/Switch.Set" => {
                let was_on = self.is_on();

                self.turn(query["on"] == "true");

                Said::well(json!({"was_on": was_on}))
            }

            other => panic!("a Shelly does not know {other}"),
        }
    }

    fn home_assistant(&self, asked: &Asked, path: &str) -> Said {
        if asked.authorization != format!("Bearer {PASSWORD}") {
            return Said::refused(None);
        }

        let is_on = match path {
            "/api/states/switch.printer" => self.is_on(),
            "/api/services/switch/turn_on" => self.turn(true),
            "/api/services/switch/turn_off" => self.turn(false),
            other => panic!("Home Assistant does not know {other}"),
        };

        if path.starts_with("/api/services") {
            assert_eq!(asked.body, r#"{"entity_id":"switch.printer"}"#);
        }

        Said::well(json!({
            "entity_id": "switch.printer",
            "state": if is_on { "on" } else { "off" }
        }))
    }
}
