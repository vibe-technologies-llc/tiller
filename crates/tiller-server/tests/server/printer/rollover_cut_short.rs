use std::{fs, net::SocketAddr, path::Path, time::Duration};

use serde_json::{Value, json};
use tempfile::TempDir;
use tiller_config::Config;
use tiller_machine::ServiceAction::{Start, Stop};
use tiller_server::{App, Ended, Host, Limits, Registry, ServerError, serve};
use tiller_sim::{Arrival, Installation, Simulator};
use tiller_store::{Bounds, Store, StoreError};
use tokio::{
    net::TcpListener,
    runtime::Runtime,
    sync::oneshot,
    task::JoinHandle,
    time::{sleep, timeout},
};

use crate::printer::{
    bench::{Client, PATIENCE},
    host::{Computer, Hang, STOP, of},
};

const ROLLOVER: &str = "server.logs.rollover";
const BETWEEN_LOOKS: Duration = Duration::from_millis(5);

type Meddle = fn(&Computer);

struct Tillerd {
    runtime: Option<Runtime>,
    address: SocketAddr,
    app: App,
    stop: Option<oneshot::Sender<()>>,
    ended: JoinHandle<Result<Ended, ServerError>>,
}

struct Place {
    folder: TempDir,
    computer: Computer,
    _simulator: Simulator,
}

impl Drop for Tillerd {
    fn drop(&mut self) {
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_background();
        }
    }
}

impl Tillerd {
    async fn is_asked_to_stop(&mut self) -> Ended {
        let _ = self.stop.take().unwrap().send(());

        self.ends().await
    }

    async fn ends(&mut self) -> Ended {
        timeout(PATIENCE, &mut self.ended)
            .await
            .unwrap()
            .unwrap()
            .unwrap()
    }

    async fn owes_a_start(&self) -> bool {
        self.app
            .store()
            .read(|store| Ok(store.stopped_klipper()?.is_some()))
            .await
            .unwrap()
    }

    async fn client(&self) -> Client {
        Client::connect(self.address, "/websocket").await.unwrap()
    }
}

async fn until(what: &str, holds: impl AsyncFn() -> bool) {
    let seen = timeout(PATIENCE, async {
        while !holds().await {
            sleep(BETWEEN_LOOKS).await;
        }
    });

    assert!(seen.await.is_ok(), "never saw {what}");
}

impl Place {
    fn build() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let (computer, _host) = Computer::build(false);
        let gcodes = folder.path().join("data/gcodes");
        let log = folder.path().join("klippy.log");

        fs::create_dir_all(&gcodes).unwrap();
        fs::write(&log, "Start printer").unwrap();

        let simulator =
            Simulator::start(folder.path().join("klippy.sock"), gcodes, Arrival::Ready).unwrap();

        simulator.vanish().unwrap();
        simulator
            .install(Installation {
                klipper_path: folder.path().join("klipper"),
                log_file: log,
            })
            .unwrap();
        simulator.come_back(Arrival::Ready).unwrap();

        Self {
            folder,
            computer,
            _simulator: simulator,
        }
    }

    fn data(&self) -> std::path::PathBuf {
        self.folder.path().join("data")
    }

    fn assemble(&self, host: Host) -> Result<App, ServerError> {
        let mut config = Config::default();

        config.files.data = Some(self.data());
        config.files.klipper = Some(self.folder.path().join("klipper"));
        config.klippy.socket = Some(self.folder.path().join("klippy.sock"));

        let limits = Limits {
            save_again_after: Duration::from_millis(10),
            farewell: Duration::from_millis(50),
            ..Limits::default()
        };

        App::assemble_on(host, config, Registry::default(), limits)
    }

    async fn start_tillerd(&self) -> Tillerd {
        let runtime = Runtime::new().unwrap();
        let inside = runtime.enter();

        let app = loop {
            match self.assemble(self.computer.host()) {
                Ok(app) => break app,

                Err(ServerError::Store(StoreError::Open { .. })) => {
                    std::thread::sleep(BETWEEN_LOOKS);
                }

                Err(error) => panic!("{error}"),
            }
        };

        drop(inside);

        let kept = app.clone();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let listener = listener.into_std().unwrap();
        let (stop, stopped) = oneshot::channel();

        let ended = runtime.spawn(async move {
            serve(app, TcpListener::from_std(listener).unwrap(), async {
                let _ = stopped.await;
            })
            .await
        });

        Tillerd {
            runtime: Some(runtime),
            address,
            app: kept,
            stop: Some(stop),
            ended,
        }
    }

    async fn start_and_ask_for_a_rollover(&self) -> (Tillerd, Client) {
        let tillerd = self.start_tillerd().await;
        let mut client = tillerd.client().await;
        let kept = json!({"namespace": "tiller", "key": "klipper"});

        while client
            .ask("server.database.get_item", kept.clone())
            .await
            .map_or(Value::Null, |item| item["value"]["log"].clone())
            .is_null()
        {
            sleep(BETWEEN_LOOKS).await;
        }

        until("that nothing prints", async || {
            tillerd.app.print().current().is_none()
        })
        .await;

        client
            .call(ROLLOVER, json!({"application": "klipper"}))
            .await;

        (tillerd, client)
    }

    async fn hangs(&self) {
        until("the service manager hang", async || {
            self.computer.services.lock().is_hanging
        })
        .await;
    }

    async fn killed_at(&self, step: Hang) {
        self.computer.services.lock().hangs = Some(step);

        let (tillerd, _client) = self.start_and_ask_for_a_rollover().await;

        self.hangs().await;
        drop(tillerd);
        self.computer.services.lock().hangs = None;
    }

    async fn settles(&self, tillerd: Tillerd) {
        let is_running = async || self.is_answered(&tillerd).await;

        until("tillerd", is_running).await;
        until("the start settled", async || !tillerd.owes_a_start().await).await;
        drop(tillerd);
    }

    async fn is_answered(&self, tillerd: &Tillerd) -> bool {
        tillerd
            .client()
            .await
            .ask("server.info", json!({}))
            .await
            .is_ok()
    }

    async fn owes_a_start(&self) -> bool {
        loop {
            match Store::open(&self.data(), Bounds::default()) {
                Ok(store) => return store.stopped_klipper().unwrap().is_some(),
                Err(StoreError::Open { .. }) => sleep(BETWEEN_LOOKS).await,
                Err(error) => panic!("{error}"),
            }
        }
    }

    fn klipper_runs(&self) -> bool {
        self.computer.services.lock().runs("klipper")
    }

    fn done(&self) -> Vec<String> {
        self.computer.done()
    }
}

fn names_in(folder: &Path) -> Vec<String> {
    let mut names = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.starts_with("klippy.log"))
        .collect::<Vec<_>>();

    names.sort();
    names
}

#[tokio::test]
async fn a_tillerd_killed_at_any_step_of_a_rollover_leaves_klipper_running_once_it_is_back() {
    for (step, done) in [
        (Hang::Before(Stop), &[][..]),
        (Hang::After(Stop), &["stop klipper", "start klipper"]),
        (Hang::Before(Start), &["stop klipper", "start klipper"]),
        (Hang::After(Start), &["stop klipper", "start klipper"]),
    ] {
        let place = Place::build();

        place.killed_at(step).await;

        let tillerd = place.start_tillerd().await;

        until("klipper run", async || place.klipper_runs()).await;
        place.settles(tillerd).await;

        assert_eq!(place.done(), done, "{step:?}");
        assert!(!place.owes_a_start().await, "{step:?}");
    }
}

#[tokio::test]
async fn a_tillerd_killed_while_klipper_takes_its_time_to_stop_has_it_start_again() {
    let place = Place::build();

    place.computer.services.lock().never_stop = true;

    let (tillerd, _client) = place.start_and_ask_for_a_rollover().await;

    until("klipper stopping", async || !place.klipper_runs()).await;
    drop(tillerd);

    let _tillerd = place.start_tillerd().await;

    until("klipper run", async || place.klipper_runs()).await;
}

#[tokio::test]
async fn a_tillerd_that_ends_amid_a_rollover_starts_klipper_before_it_is_gone() {
    let place = Place::build();

    place.computer.services.lock().never_stop = true;

    let (mut tillerd, _client) = place.start_and_ask_for_a_rollover().await;

    until("klipper stopping", async || !place.klipper_runs()).await;

    assert!(matches!(tillerd.is_asked_to_stop().await, Ended::Stopped));
    assert!(place.klipper_runs());
    assert_eq!(names_in(place.folder.path()), ["klippy.log"]);

    drop(tillerd);

    assert!(!place.owes_a_start().await);
}

#[tokio::test]
async fn a_tillerd_that_starts_again_amid_a_rollover_starts_klipper_first() {
    let place = Place::build();

    place.computer.services.lock().never_stop = true;

    let (mut tillerd, mut client) = place.start_and_ask_for_a_rollover().await;

    until("klipper stopping", async || !place.klipper_runs()).await;
    client.call("server.restart", json!({})).await;

    assert!(matches!(tillerd.ends().await, Ended::ToStartAgain { .. }));
    assert!(place.klipper_runs());
}

#[tokio::test]
async fn a_klipper_that_somebody_stopped_since_or_another_boot_found_stopped_stays_stopped() {
    let meddling: [(&str, Meddle); 2] = [
        ("stopped by hand", |computer| {
            computer.somebody(Start, "klipper");
            computer.somebody(Stop, "klipper");
        }),
        ("another boot", |computer| computer.boots("second boot")),
    ];

    for (what, meddle) in meddling {
        let place = Place::build();

        place.killed_at(Hang::After(Stop)).await;
        meddle(&place.computer);

        let tillerd = place.start_tillerd().await;

        place.settles(tillerd).await;

        assert_eq!(place.done(), ["stop klipper"], "{what}");
        assert!(!place.klipper_runs(), "{what}");
        assert!(!place.owes_a_start().await, "{what}");
    }
}

#[tokio::test]
async fn a_start_that_failed_is_still_owed_by_the_next_tillerd() {
    let place = Place::build();

    place.computer.services.lock().cannot_start = true;

    let (tillerd, mut client) = place.start_and_ask_for_a_rollover().await;

    until("a start that fails", async || {
        place
            .done()
            .last()
            .is_some_and(|done| done == "start klipper")
    })
    .await;
    client.ask("server.info", json!({})).await.unwrap();
    drop(tillerd);

    assert!(place.owes_a_start().await);

    place.computer.services.lock().cannot_start = false;

    let _tillerd = place.start_tillerd().await;

    until("klipper run", async || place.klipper_runs()).await;
}

#[tokio::test]
async fn a_client_that_stops_klipper_amid_a_rollover_has_it_stopped_in_the_end() {
    let place = Place::build();

    place.computer.services.lock().never_stop = true;

    let (tillerd, _client) = place.start_and_ask_for_a_rollover().await;

    until("klipper stopping", async || !place.klipper_runs()).await;

    let mut another = tillerd.client().await;

    let stopping = another.call(STOP, of("klipper")).await;

    another.ask("server.info", json!({})).await.unwrap();

    assert_eq!(place.done(), ["stop klipper"]);

    place.computer.services.lock().never_stop = false;
    place.computer.somebody(Stop, "klipper");

    assert_eq!(another.reply_to(stopping).await, Ok(json!("ok")));
    assert_eq!(
        place.done(),
        ["stop klipper", "start klipper", "stop klipper"]
    );
    assert!(!place.klipper_runs());
}
