use std::{collections::VecDeque, fs, time::Duration};

use serde_json::{Value, json};
use tempfile::TempDir;
use tiller_protocol::StatusTree;
use tiller_sim::{Arrival, Simulator};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::{
        UnixStream,
        unix::{OwnedReadHalf, OwnedWriteHalf},
    },
};

const TERMINATOR: u8 = 0x03;

pub struct Bench {
    pub simulator: Simulator,
    folder: TempDir,
}

impl Bench {
    pub fn new(arrival: Arrival) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let gcodes = folder.path().join("gcodes");

        fs::create_dir(&gcodes).unwrap();

        Self {
            simulator: Simulator::start(folder.path().join("klippy.sock"), gcodes, arrival)
                .unwrap(),
            folder,
        }
    }

    pub fn ready() -> Self {
        Self::new(Arrival::Ready)
    }

    pub fn write_gcode(&self, name: &str, gcode: &str) {
        let path = self.folder.path().join("gcodes").join(name);

        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, gcode).unwrap();
    }

    pub fn advance(&self, seconds: f64) {
        self.simulator
            .advance(Duration::from_secs_f64(seconds))
            .unwrap();
    }

    pub fn advance_until(&self, longest: u64, holds: impl Fn(&StatusTree) -> bool) {
        let has_happened = self
            .simulator
            .advance_until(Duration::from_secs(longest), holds)
            .unwrap();

        assert!(has_happened, "it did not happen in {longest} s");
    }

    pub async fn connect(&self) -> Client {
        Client::connect(&self.simulator).await.unwrap()
    }
}

pub struct Client {
    reader: BufReader<OwnedReadHalf>,
    writer: OwnedWriteHalf,
    last_id: u64,
    replies: Vec<Value>,
    updates: VecDeque<Value>,
}

impl Client {
    pub async fn connect(simulator: &Simulator) -> std::io::Result<Self> {
        let (reader, writer) = UnixStream::connect(simulator.path()).await?.into_split();

        Ok(Self {
            reader: BufReader::new(reader),
            writer,
            last_id: 0,
            replies: Vec::new(),
            updates: VecDeque::new(),
        })
    }

    pub async fn send_raw(&mut self, text: &str) {
        self.writer.write_all(text.as_bytes()).await.unwrap();
        self.writer.write_all(&[TERMINATOR]).await.unwrap();
    }

    pub async fn send(&mut self, method: &str, params: Value) -> u64 {
        self.last_id += 1;

        let request = json!({"id": self.last_id, "method": method, "params": params});

        self.send_raw(&request.to_string()).await;
        self.last_id
    }

    pub async fn run(&mut self, script: &str) -> u64 {
        self.send("gcode/script", json!({"script": script})).await
    }

    pub async fn receive(&mut self) -> Option<Value> {
        let mut message = Vec::new();

        self.reader
            .read_until(TERMINATOR, &mut message)
            .await
            .ok()?;

        (message.pop()? == TERMINATOR).then(|| serde_json::from_slice(&message).unwrap())
    }

    pub async fn reply(&mut self, id: u64) -> Result<Value, String> {
        loop {
            if let Some(index) = self.replies.iter().position(|reply| reply["id"] == id) {
                return outcome(self.replies.swap_remove(index));
            }

            self.take_in_one().await;
        }
    }

    pub async fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.send(method, params).await;

        self.reply(id).await
    }

    pub async fn script(&mut self, script: &str) -> Result<Value, String> {
        self.call("gcode/script", json!({"script": script})).await
    }

    pub async fn has_reply(&mut self, id: u64) -> bool {
        self.read_what_was_sent().await;
        self.replies.iter().any(|reply| reply["id"] == id)
    }

    pub async fn updates(&mut self) -> Vec<Value> {
        self.read_what_was_sent().await;
        self.updates.drain(..).collect()
    }

    pub async fn output(&mut self) -> Vec<String> {
        self.updates()
            .await
            .into_iter()
            .filter_map(|update| Some(update["params"]["response"].as_str()?.to_owned()))
            .collect()
    }

    pub async fn is_hung_up(&mut self) -> bool {
        while let Some(message) = self.receive().await {
            self.keep(message);
        }

        true
    }

    pub fn kept_reply(&self, id: u64) -> Option<&Value> {
        self.replies.iter().find(|reply| reply["id"] == id)
    }

    async fn read_what_was_sent(&mut self) {
        let id = self.send("info", json!({})).await;

        while !self.replies.iter().any(|reply| reply["id"] == id) {
            self.take_in_one().await;
        }

        self.replies.retain(|reply| reply["id"] != id);
    }

    async fn take_in_one(&mut self) {
        let message = self.receive().await.expect("the simulator hung up");

        self.keep(message);
    }

    fn keep(&mut self, message: Value) {
        if message.get("id").is_some() {
            self.replies.push(message);
        } else {
            self.updates.push_back(message);
        }
    }
}

fn outcome(mut reply: Value) -> Result<Value, String> {
    if let Some(error) = reply.get("error") {
        assert_eq!(error["error"], "WebRequestError");

        return Err(error["message"].as_str().unwrap().to_owned());
    }

    Ok(reply["result"].take())
}
