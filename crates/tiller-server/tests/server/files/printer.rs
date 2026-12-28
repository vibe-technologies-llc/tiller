use std::{
    fs,
    net::SocketAddr,
    path::{Path, PathBuf},
    time::Duration,
};

use futures_util::{SinkExt as _, StreamExt as _};
use serde_json::{Value, json};
use tempfile::TempDir;
use tiller_camera::Priority;
use tiller_config::Config;
use tiller_machine::Machine;
use tiller_protocol::{
    KlippyState,
    objects::{JobState, PRINT_STATS},
};
use tiller_server::{App, Ended, Host, Limits, Registry, ServerError, serve};
use tiller_sim::{Arrival, Installation, Simulator};
use tiller_store::{Bounds, Job, JobOrder, JobQuery, QueuedJob, Store};
use tokio::{
    io::{AsyncReadExt as _, AsyncWriteExt as _},
    net::{TcpListener, TcpStream, UnixStream},
    sync::oneshot,
    task::JoinHandle,
    time::{sleep, timeout},
};
use tokio_tungstenite::{WebSocketStream, client_async, tungstenite::Message};

pub const PATIENCE: Duration = Duration::from_secs(20);

pub const LONG_PRINT: &str = "G28\nG1 X200 F300\nG1 X0\nG1 X200\nG1 X0\n";

const KLIPPY: &str = "klippy.sock";
const STORE: &str = "tiller.redb";

pub struct Printer {
    pub app: App,
    pub address: SocketAddr,
    pub home: TempDir,
    klipper: Option<Simulator>,
    stop: oneshot::Sender<()>,
    serving: JoinHandle<Result<Ended, ServerError>>,
}

impl Printer {
    pub async fn start() -> Self {
        Self::start_with(Limits::default()).await
    }

    pub async fn start_with(limits: Limits) -> Self {
        Self::start_in(tempfile::tempdir().unwrap(), limits).await
    }

    pub async fn start_in(home: TempDir, limits: Limits) -> Self {
        Self::start_installed(no_computer(), home, limits, Config::default()).await
    }

    async fn start_installed(
        host: Host,
        home: TempDir,
        limits: Limits,
        mut config: Config,
    ) -> Self {
        for folder in ["data/logs", "klipper/config", "klipper/docs"] {
            fs::create_dir_all(home.path().join(folder)).unwrap();
        }

        config.files.klipper = Some(home.path().join("klipper"));

        Self::start_configured(host, home, limits, config).await
    }

    pub async fn start_on(
        host: Host,
        home: TempDir,
        klipper: Option<PathBuf>,
        limits: Limits,
    ) -> Self {
        let mut config = Config::default();

        config.files.klipper = klipper;

        Self::start_configured(host, home, limits, config).await
    }

    async fn start_configured(
        host: Host,
        home: TempDir,
        limits: Limits,
        mut config: Config,
    ) -> Self {
        config.files.data = Some(home.path().join("data"));
        config.klippy.socket = Some(home.path().join(KLIPPY));

        let app = App::assemble_on(host, config, Registry::default(), limits).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();

        let (stop, stopped) = oneshot::channel();
        let serving = tokio::spawn(serve(app.clone(), listener, async {
            let _ = stopped.await;
        }));

        timeout(PATIENCE, app.gcodes().until_looked_over())
            .await
            .unwrap();

        Self {
            app,
            address,
            home,
            klipper: None,
            stop,
            serving,
        }
    }

    pub async fn start_following_links_into(home: TempDir, linked: &[&str]) -> Self {
        let mut config = Config::default();

        config.files.linked = linked
            .iter()
            .map(|folder| home.path().join(folder))
            .collect();

        Self::start_installed(no_computer(), home, Limits::default(), config).await
    }

    pub async fn start_beside_klipper(limits: Limits) -> Self {
        Self::start_beside_klipper_on(no_computer(), limits).await
    }

    pub async fn start_beside_klipper_on(host: Host, limits: Limits) -> Self {
        Box::pin(Self::start_beside_klipper_configured(
            host,
            limits,
            Config::default(),
        ))
        .await
    }

    pub async fn start_labelling_objects_beside_klipper() -> Self {
        let mut config = Config::default();

        config.files.enable_object_processing = true;

        Self::start_beside_klipper_configured(no_computer(), Limits::default(), config).await
    }

    pub async fn start_beside_klipper_configured(
        host: Host,
        limits: Limits,
        config: Config,
    ) -> Self {
        let home = tempfile::tempdir().unwrap();
        let gcodes = home.path().join("data/gcodes");

        fs::create_dir_all(&gcodes).unwrap();

        let klipper = Simulator::start(home.path().join(KLIPPY), gcodes, Arrival::Ready).unwrap();
        let printer = Self {
            klipper: Some(klipper),
            ..Self::start_installed(host, home, limits, config).await
        };

        printer.sees_job(JobState::Standby).await;
        printer
    }

    pub fn klipper_arrives(&mut self, installation: Installation) {
        let socket = self.home.path().join(KLIPPY);
        let klipper = Simulator::start(socket, self.at("gcodes"), Arrival::Ready).unwrap();

        klipper.install(installation).unwrap();

        self.klipper = Some(klipper);
    }

    pub async fn start_over(files: &[(&str, &str)]) -> Self {
        let home = tempfile::tempdir().unwrap();

        for (path, contents) in files {
            write_below(&home.path().join("data"), path, contents);
        }

        let mut limits = Limits::default();

        limits.watch.quiet = Duration::from_millis(25);
        Self::start_in(home, limits).await
    }

    pub async fn stopped(self) -> TempDir {
        self.stopped_but_for_klipper().await.0
    }

    pub async fn started_anew_on(self, host: Host, limits: Limits) -> Self {
        self.started_anew_configured(host, limits, Config::default())
            .await
    }

    pub async fn started_anew_configured(self, host: Host, limits: Limits, config: Config) -> Self {
        let (home, klipper) = self.stopped_but_for_klipper().await;

        Self {
            klipper,
            ..Self::start_installed(host, home, limits, config).await
        }
    }

    pub async fn stopped_while(self, meanwhile: impl FnOnce(&Simulator)) -> Stopped {
        let (home, klipper) = self.stopped_but_for_klipper().await;

        meanwhile(klipper.as_ref().unwrap());

        Stopped { home, klipper }
    }

    async fn stopped_but_for_klipper(self) -> (TempDir, Option<Simulator>) {
        let Self {
            app,
            home,
            klipper,
            stop,
            serving,
            ..
        } = self;

        stop.send(()).unwrap();
        timeout(PATIENCE, serving).await.unwrap().unwrap().unwrap();
        drop(app);

        timeout(PATIENCE, async {
            while Store::open(&home.path().join("data"), Bounds::default()).is_err() {
                sleep(Duration::from_millis(1)).await;
            }
        })
        .await
        .unwrap();

        (home, klipper)
    }

    pub async fn cut_the_link(&self) {
        let socket = self.home.path().join(KLIPPY);

        fs::rename(&socket, socket.with_extension("cut")).unwrap();
        self.klipper().drop_connections();
        self.reaches(KlippyState::Disconnected).await;
    }

    pub fn mend_the_link(&self) {
        let socket = self.home.path().join(KLIPPY);

        fs::rename(socket.with_extension("cut"), &socket).unwrap();
    }

    pub async fn klipper_gets_past_us(&self, script: &str) -> UnixStream {
        let call = json!({"id": 1, "method": "gcode/script", "params": {"script": script}});
        let socket = self.home.path().join(KLIPPY);

        let mut klipper = UnixStream::connect(socket).await.unwrap();

        klipper
            .write_all(format!("{call}\x03").as_bytes())
            .await
            .unwrap();

        klipper
    }

    pub async fn job_queue_after_a_crash_now(&self) -> Vec<QueuedJob> {
        timeout(
            PATIENCE,
            self.left_by_a_crash_now(|store| store.job_queue().unwrap()),
        )
        .await
        .unwrap()
    }

    pub async fn knows_the_process_that_prints(&self) {
        let is_known = async {
            while !self
                .left_by_a_crash_now(|store| {
                    store
                        .last_print()
                        .unwrap()
                        .is_some_and(|last| last.klipper.is_some())
                })
                .await
            {
                sleep(Duration::from_millis(5)).await;
            }
        };

        timeout(PATIENCE, is_known).await.unwrap();
    }

    async fn left_by_a_crash_now<T>(&self, look: impl Fn(&Store) -> T) -> T {
        let CrashedStore(folder) = self.a_crash_leaves().await;

        look(&Store::open(folder.path(), Bounds::default()).unwrap())
    }

    pub async fn a_crash_leaves(&self) -> CrashedStore {
        loop {
            let folder = tempfile::tempdir().unwrap();

            fs::copy(self.at(STORE), folder.path().join(STORE)).unwrap();

            if Store::open(folder.path(), Bounds::default()).is_ok() {
                return CrashedStore(folder);
            }

            sleep(Duration::from_millis(1)).await;
        }
    }

    pub async fn says_in_the_console(&self, beginning: &str) {
        let is_said = async {
            loop {
                let kept = self.get("/server/gcode_store").await.json();

                let lines = kept["result"]["gcode_store"].as_array().unwrap();

                if lines
                    .iter()
                    .any(|line| line["message"].as_str().unwrap().starts_with(beginning))
                {
                    return;
                }

                sleep(Duration::from_millis(5)).await;
            }
        };

        timeout(PATIENCE, is_said).await.unwrap();
    }

    pub async fn reaches(&self, state: KlippyState) {
        let mut snapshots = self.app.firmware().watch();

        let reached = snapshots.wait_for(|snapshot| snapshot.state == state);

        timeout(PATIENCE, reached).await.unwrap().unwrap();
    }

    pub fn klipper(&self) -> &Simulator {
        self.klipper.as_ref().unwrap()
    }

    pub async fn sees_job(&self, state: JobState) {
        let mut snapshots = self.app.firmware().watch();

        let seen = snapshots.wait_for(|snapshot| {
            snapshot
                .status
                .raw(PRINT_STATS)
                .is_some_and(|job| job["state"] == json!(state))
        });

        timeout(PATIENCE, seen).await.unwrap().unwrap();
    }

    pub async fn starts_to_print(&self, name: &str) {
        let started = self
            .json("POST /printer/print/start", json!({"filename": name}))
            .await;

        assert_eq!(started.status, 200);

        self.klipper().advance(Duration::from_secs(5)).unwrap();
        self.sees_job(JobState::Printing).await;
    }

    pub fn at(&self, path: &str) -> PathBuf {
        self.home.path().join("data").join(path)
    }

    pub fn put(&self, path: &str, contents: impl AsRef<[u8]>) {
        write_below(&self.home.path().join("data"), path, contents);
    }

    pub fn text(&self, path: &str) -> String {
        fs::read_to_string(self.at(path)).unwrap()
    }

    pub fn names(&self, path: &str) -> Vec<String> {
        let mut names = fs::read_dir(self.at(path))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect::<Vec<_>>();

        names.sort();

        names
    }

    pub async fn stream(&self) -> TcpStream {
        TcpStream::connect(self.address).await.unwrap()
    }

    pub async fn connect(&self) -> Client {
        let (socket, _) = client_async(
            format!("ws://{}/websocket", self.address),
            self.stream().await,
        )
        .await
        .unwrap();
        let mut client = Client { socket, last_id: 0 };

        client.ask("server.info", json!({})).await;

        client
    }

    pub async fn http(&self, line: &str, headers: &[(&str, &str)], body: &[u8]) -> Reply {
        let mut request = format!(
            "{line} HTTP/1.1\r\nhost: printer.local:7125\r\nconnection: close\r\n\
             content-length: {}\r\n",
            body.len()
        );

        for (name, value) in headers {
            request.extend([name, ": ", value, "\r\n"]);
        }

        request.push_str("\r\n");

        let mut stream = self.stream().await;
        let mut answer = Vec::new();

        stream.write_all(request.as_bytes()).await.unwrap();
        stream.write_all(body).await.unwrap();
        timeout(PATIENCE, stream.read_to_end(&mut answer))
            .await
            .unwrap()
            .unwrap();

        Reply::read(&answer)
    }

    pub async fn get(&self, path: &str) -> Reply {
        self.http(&format!("GET {path}"), &[], b"").await
    }

    pub async fn json(&self, line: &str, body: Value) -> Reply {
        let kind = [("content-type", "application/json")];

        self.http(line, &kind, body.to_string().as_bytes()).await
    }

    pub async fn upload(&self, form: &Form) -> Reply {
        let body = form.whole();

        self.http(
            "POST /server/files/upload",
            &[("content-type", Form::KIND)],
            &body,
        )
        .await
    }
}

pub struct CrashedStore(TempDir);

pub struct Stopped {
    home: TempDir,
    klipper: Option<Simulator>,
}

impl Stopped {
    pub fn takes_back_the_end_of_the_last_job(&self) {
        let store = Store::open(&self.home.path().join("data"), Bounds::default()).unwrap();
        let newest = JobQuery {
            ended_before: None,
            started_after: None,
            order: JobOrder::NewestFirst,
            skipped: 0,
            at_most: 1,
        };

        let (id, job) = store.jobs(&newest).unwrap().remove(0);

        store.keep_job(Some(id), &Job { end: None, ..job }).unwrap();
    }

    pub fn finds(&self, CrashedStore(folder): CrashedStore) {
        let kept = self.home.path().join("data").join(STORE);

        fs::copy(folder.path().join(STORE), kept).unwrap();
    }

    pub async fn started(self, host: Host, limits: Limits) -> Printer {
        self.started_configured(host, limits, Config::default())
            .await
    }

    pub async fn started_configured(self, host: Host, limits: Limits, config: Config) -> Printer {
        Printer {
            klipper: self.klipper,
            ..Printer::start_installed(host, self.home, limits, config).await
        }
    }
}

pub fn no_computer() -> Host {
    Host::new(Machine::absent()).with_programs_at(Priority::Inherited)
}

fn write_below(folder: &Path, path: &str, contents: impl AsRef<[u8]>) {
    let path = folder.join(path);

    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
}

#[derive(Default)]
pub struct Form(Vec<u8>);

impl Form {
    pub const KIND: &str = "multipart/form-data; boundary=----------------------d74496d66958873e";
    pub const BOUNDARY: &str = "----------------------d74496d66958873e";

    pub fn field(mut self, name: &str, value: &str) -> Self {
        self.0.extend_from_slice(
            format!(
                "--{}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n",
                Self::BOUNDARY
            )
            .as_bytes(),
        );

        self
    }

    pub fn file(mut self, name: &str, contents: impl AsRef<[u8]>) -> Self {
        self.0.extend_from_slice(Self::file_head(name).as_bytes());
        self.0.extend_from_slice(contents.as_ref());
        self.0.extend_from_slice(b"\r\n");

        self
    }

    pub fn file_head(name: &str) -> String {
        format!(
            "--{}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\n\
             Content-Type: application/octet-stream\r\n\r\n",
            Self::BOUNDARY
        )
    }

    pub fn whole(&self) -> Vec<u8> {
        [&self.0, format!("--{}--\r\n", Self::BOUNDARY).as_bytes()].concat()
    }
}

#[derive(Debug)]
pub struct Reply {
    pub status: u16,
    pub head: String,
    pub body: Vec<u8>,
}

impl Reply {
    fn read(answer: &[u8]) -> Self {
        let end = answer
            .windows(4)
            .position(|window| window == b"\r\n\r\n")
            .unwrap();
        let head = String::from_utf8(answer[..end].to_vec()).unwrap();

        Self {
            status: head.split(' ').nth(1).unwrap().parse().unwrap(),
            body: answer[end + 4..].to_vec(),
            head,
        }
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.head
            .lines()
            .filter_map(|line| line.split_once(": "))
            .find(|(known, _)| known.eq_ignore_ascii_case(name))
            .map(|(_, value)| value)
    }

    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap()
    }

    pub fn message(&self) -> String {
        self.json()["error"]["message"].as_str().unwrap().to_owned()
    }
}

pub struct Client {
    socket: WebSocketStream<TcpStream>,
    last_id: u64,
}

impl Client {
    pub async fn send(&mut self, method: &str, params: Value) -> u64 {
        self.last_id += 1;

        let call =
            json!({"jsonrpc": "2.0", "method": method, "params": params, "id": self.last_id});

        self.socket
            .send(Message::text(call.to_string()))
            .await
            .unwrap();

        self.last_id
    }

    pub async fn receive(&mut self) -> Value {
        loop {
            let message = timeout(PATIENCE, self.socket.next()).await.unwrap();

            if let Message::Text(text) = message.unwrap().unwrap() {
                return serde_json::from_str(&text).unwrap();
            }
        }
    }

    pub async fn ask(&mut self, method: &str, params: Value) -> Value {
        let id = self.send(method, params).await;

        loop {
            let message = self.receive().await;

            if message["id"] == id {
                return message;
            }
        }
    }

    pub async fn changed(&mut self) -> Value {
        let mut message = self.receive().await;

        assert_eq!(message["method"], "notify_filelist_changed", "{message}");
        assert_eq!(message["params"].as_array().unwrap().len(), 1);

        message["params"][0].take()
    }
}
