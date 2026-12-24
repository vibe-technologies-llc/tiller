use std::{
    fs,
    rc::Rc,
    sync::mpsc::{Receiver, Sender, channel},
    time::{Duration, Instant},
};

use gpui::{
    AppContext as _, Entity, TestAppContext, TestBackgroundExecutorExt as _, WindowDecorations,
};
use serde_json::json;
use tempfile::TempDir;
use tiller_client::Page;

use super::*;
use crate::{
    desk::Desk,
    instance::{Arrival, Claim, claim},
    memory::Memory,
    test_folder,
    ui::{Shown, prepare},
    vault::pretend::Pretend,
    window::TheWindow,
};

const PATIENCE: Duration = Duration::from_secs(5);
const BETWEEN_LOOKS: Duration = Duration::from_millis(2);
const NOBODY_LISTENS: &str = "127.0.0.1:9";

struct Lines(Sender<Vec<u8>>);

struct Typed {
    lines: Receiver<Vec<u8>>,
    left: Vec<u8>,
}

struct Client {
    typed: Option<Sender<Vec<u8>>>,
    heard: Receiver<Vec<u8>>,
    running: Option<thread::JoinHandle<io::Result<()>>>,
    next: u64,
}

impl Write for Lines {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0
            .send(bytes.to_vec())
            .map_err(|_| io::ErrorKind::BrokenPipe)?;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl io::Read for Typed {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if self.left.is_empty() {
            self.left = self.lines.recv().unwrap_or_default();
        }

        let count = self.left.len().min(buffer.len());

        buffer[..count].copy_from_slice(&self.left[..count]);
        self.left.drain(..count);
        Ok(count)
    }
}

impl Client {
    fn start(folder: &TempDir) -> Self {
        let (typed, lines) = channel();
        let (said, heard) = channel();
        let mut bridge = Bridge::new(folder.path(), Lines(said));
        let input = Typed {
            lines,
            left: Vec::new(),
        };

        Self {
            typed: Some(typed),
            heard,
            running: Some(thread::spawn(move || bridge.run(BufReader::new(input)))),
            next: 0,
        }
    }

    fn ask(&mut self, cx: &TestAppContext, method: &str, params: &Value) -> Value {
        let request = json!({
            "jsonrpc": "2.0", "id": self.next, "method": method, "params": params
        });

        self.next += 1;
        self.typed
            .as_ref()
            .unwrap()
            .send(format!("{request}\n").into_bytes())
            .unwrap();

        let mut said = Vec::new();
        let given_up_at = Instant::now() + PATIENCE;

        while !said.ends_with(b"\n") {
            cx.run_until_parked();

            match self.heard.try_recv() {
                Ok(piece) => said.extend(piece),
                Err(_) => thread::sleep(BETWEEN_LOOKS),
            }

            assert!(Instant::now() < given_up_at, "never answered: {method}");
        }

        serde_json::from_slice(&said).unwrap()
    }

    fn shake_hands(&mut self, cx: &TestAppContext) {
        self.ask(
            cx,
            "initialize",
            &json!({"protocolVersion": "2025-11-25", "clientInfo": {"name": "Tester"}}),
        );
    }

    fn call(&mut self, cx: &TestAppContext, tool: &str) -> Value {
        self.ask(cx, "tools/call", &json!({"name": tool}))["result"].clone()
    }
}

fn start(folder: &TempDir, cx: &mut TestAppContext) -> Entity<Desk> {
    let settings = folder.path().join("desktop.toml");
    let Claim::Ours(door) = claim(folder.path(), Arrival::Raise(None), Timing::USUAL).unwrap()
    else {
        panic!("somebody else has the folder");
    };

    fs::write(
        &settings,
        format!("version = 3\n[[printers]]\nname = \"Bench\"\naddress = \"{NOBODY_LISTENS}\"\n"),
    )
    .unwrap();
    cx.executor().allow_parking();

    cx.update(|cx| {
        prepare(cx);

        let desk =
            cx.new(|cx| Desk::new(Memory::open(Ok(settings)), Rc::new(Pretend::default()), cx));

        TheWindow::open(
            desk.clone(),
            Shown::Page(Page::Dashboard),
            WindowDecorations::Server,
            None,
            cx,
        );
        TheWindow::answer(door.open(), cx);
        desk
    })
}

fn words(result: &Value) -> &str {
    result["content"][0]["text"].as_str().unwrap()
}

#[gpui::test]
fn without_the_app_the_tools_are_listed_and_each_says_that_it_is_not_running(
    cx: &mut TestAppContext,
) {
    let folder = tempfile::tempdir().unwrap();
    let mut client = Client::start(&folder);

    client.shake_hands(cx);

    let listed = client.ask(cx, "tools/list", &json!({}));

    assert_ne!(listed["result"]["tools"], json!([]));

    for tool in ["get_printer_state", "home", "emergency_stop"] {
        let result = client.call(cx, tool);

        assert_eq!(result["isError"], true);
        assert_eq!(words(&result), NOT_RUNNING);
    }

    client.typed = None;

    assert!(client.running.take().unwrap().join().unwrap().is_ok());
}

#[gpui::test]
fn a_client_comes_in_once_the_person_lets_it_and_goes_when_ended(cx: &mut TestAppContext) {
    let folder = test_folder::that_outlives_the_app(cx);
    let desk = start(&folder, cx);
    let mut client = Client::start(&folder);

    client.shake_hands(cx);

    assert_eq!(words(&client.call(cx, "list_printers")), SWITCHED_OFF);

    desk.update(cx, |desk, cx| desk.let_an_assistant_in(true, cx));

    let listed = client.call(cx, "list_printers");

    assert_eq!(listed["isError"], false);
    assert!(
        listed["content"][1]["text"]
            .as_str()
            .unwrap()
            .contains("Bench")
    );

    desk.update(cx, |desk, cx| desk.let_an_assistant_in(false, cx));

    let after = client.call(cx, "list_printers");

    assert!([SWITCHED_OFF, ENDED].contains(&words(&after)), "{after}");
    assert_eq!(words(&client.call(cx, "list_printers")), SWITCHED_OFF);
}
