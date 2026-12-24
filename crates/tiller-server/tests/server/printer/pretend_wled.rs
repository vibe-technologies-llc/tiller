use std::{net::SocketAddr, sync::Arc, time::Duration};

use parking_lot::Mutex;
use serde_json::{Value, json};
use tokio::{
    io::{AsyncReadExt as _, AsyncWriteExt as _},
    net::TcpStream,
    task::JoinHandle,
    time::{sleep, timeout},
};

use crate::{held_port::HeldPort, printer::bench::PATIENCE};

#[derive(Debug)]
struct Inside {
    shown: Value,
    leds: u32,
    uptime: u64,
    is_silent: bool,
    is_wrong: bool,
    at_once: usize,
    most_at_once: usize,
    posted: Vec<Value>,
    asked: usize,
}

pub struct PretendWled {
    pub address: SocketAddr,
    port: HeldPort,
    state: Arc<Mutex<Inside>>,
    listening: Option<JoinHandle<()>>,
}

impl Drop for PretendWled {
    fn drop(&mut self) {
        if let Some(listening) = &self.listening {
            listening.abort();
        }
    }
}

impl PretendWled {
    pub fn start(leds: u32) -> Self {
        let port = HeldPort::take();
        let mut wled = Self {
            address: ([127, 0, 0, 1], port.number).into(),
            port,
            state: Arc::new(Mutex::new(Inside {
                shown: Self::as_from_the_factory(leds),
                leds,
                uptime: 1000,
                is_silent: false,
                is_wrong: false,
                at_once: 0,
                most_at_once: 0,
                posted: Vec::new(),
                asked: 0,
            })),
            listening: None,
        };

        wled.comes_back();
        wled
    }

    fn as_from_the_factory(leds: u32) -> Value {
        json!({
            "on": true,
            "bri": 128,
            "transition": 7,
            "ps": -1,
            "pl": -1,
            "mainseg": 0,
            "seg": [{
                "id": 0, "start": 0, "stop": leds, "len": leds, "grp": 1, "spc": 0, "of": 0,
                "on": true, "frz": false, "bri": 255,
                "col": [[255, 160, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0]],
                "fx": 0, "sx": 128, "ix": 128, "pal": 0, "sel": true, "rev": false, "mi": false
            }]
        })
    }

    pub async fn goes_away(&mut self) {
        if let Some(listening) = self.listening.take() {
            listening.abort();

            let _ = listening.await;
        }
    }

    pub fn comes_back(&mut self) {
        let listener = self.port.listen();
        let state = Arc::clone(&self.state);

        self.listening = Some(tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(answer(Arc::clone(&state), stream));
            }
        }));
    }

    pub fn starts_again(&mut self) {
        {
            let mut state = self.state.lock();

            state.shown = Self::as_from_the_factory(state.leds);
            state.uptime = 1;
        }

        self.comes_back();
    }

    pub fn falls_silent(&self) {
        self.state.lock().is_silent = true;
    }

    pub fn talks_nonsense(&self, is_wrong: bool) {
        self.state.lock().is_wrong = is_wrong;
    }

    pub fn has_leds(&self, leds: u32) {
        self.state.lock().leds = leds;
    }

    pub fn is_changed_in_its_own_app(&self, change: &Value) {
        carry_out(&mut self.state.lock().shown, change);
    }

    pub fn state(&self) -> Value {
        self.state.lock().shown.clone()
    }

    pub fn posted(&self) -> Vec<Value> {
        self.state.lock().posted.clone()
    }

    pub fn asked(&self) -> usize {
        self.state.lock().asked
    }

    pub fn most_at_once(&self) -> usize {
        self.state.lock().most_at_once
    }

    pub async fn shows(&self, what: &str, holds: impl Fn(&Value) -> bool) -> Value {
        let shown = timeout(PATIENCE, async {
            loop {
                let state = self.state();

                if holds(&state) {
                    return state;
                }

                sleep(Duration::from_millis(5)).await;
            }
        });

        shown
            .await
            .unwrap_or_else(|_| panic!("it never showed {what}: {:#}", self.state()))
    }
}

async fn answer(state: Arc<Mutex<Inside>>, mut stream: TcpStream) {
    let mut head = Vec::new();

    while !head.ends_with(b"\r\n\r\n") {
        let Ok(byte) = stream.read_u8().await else {
            return;
        };

        head.push(byte);
    }

    let head = String::from_utf8(head).unwrap();
    let line = head.lines().next().unwrap().to_owned();
    let length = head
        .lines()
        .filter_map(|line| line.split_once(": "))
        .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
        .map_or(0, |(_, length)| length.parse().unwrap());
    let mut body = vec![0; length];

    stream.read_exact(&mut body).await.unwrap();

    let said = {
        let mut state = state.lock();

        state.asked += 1;
        state.at_once += 1;
        state.most_at_once = state.most_at_once.max(state.at_once);

        if state.is_silent {
            None
        } else if state.is_wrong {
            Some("<html>".to_owned())
        } else {
            match line.as_str() {
                "GET /json/si HTTP/1.1" => {}

                "POST /json/si HTTP/1.1" => {
                    let change = serde_json::from_slice::<Value>(&body).unwrap();

                    assert_eq!(change["v"], true);

                    carry_out(&mut state.shown, &change);
                    state.posted.push(change);
                }

                other => panic!("a WLED does not know {other}"),
            }

            state.uptime += 1;

            Some(
                json!({
                    "state": state.shown,
                    "info": {
                        "ver": "0.15.0",
                        "leds": {"count": state.leds, "rgbw": false, "maxseg": 32, "lc": 1},
                        "uptime": state.uptime
                    }
                })
                .to_string(),
            )
        }
    };

    if let Some(said) = said {
        let answer = format!(
            "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{said}",
            said.len()
        );

        let _ = stream.write_all(answer.as_bytes()).await;
    }

    if state.lock().is_silent {
        let _ = stream.read_u8().await;
    }

    state.lock().at_once -= 1;
}

fn carry_out(state: &mut Value, change: &Value) {
    for key in ["on", "bri", "ps", "mainseg"] {
        if !change[key].is_null() {
            state[key] = change[key].clone();
        }
    }

    let segments = match &change["seg"] {
        Value::Array(segments) => segments.clone(),
        Value::Null => return,
        segment => vec![segment.clone()],
    };

    for changed in segments {
        change_segment(state["seg"].as_array_mut().unwrap(), &changed);
    }
}

fn change_segment(segments: &mut Vec<Value>, changed: &Value) {
    let id = changed["id"].as_u64().unwrap_or_default();
    let at = segments
        .iter()
        .position(|segment| segment["id"].as_u64() == Some(id));

    if changed["stop"] == 0 {
        if let Some(at) = at {
            segments.remove(at);
        }

        return;
    }

    let at = at.unwrap_or_else(|| {
        segments.push(json!({"id": id}));
        segments.len() - 1
    });

    for (key, value) in changed.as_object().unwrap() {
        if key == "i" {
            segments[at]["frz"] = json!(true);
        } else {
            segments[at][key] = value.clone();
        }
    }
}
