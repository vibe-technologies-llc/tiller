use std::{
    env, fs,
    io::{Read, Write},
    net::{SocketAddr, TcpStream},
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{Receiver, Sender, channel},
    },
    time::{Duration, Instant},
};

use serde_json::{Value, json};
use tempfile::TempDir;
use tiller_camera::Priority;
use tiller_config::Config;
use tiller_machine::{Machine, Moment, NoKernel, NoServiceManager};
use tiller_mobile::{PrinterArea, PrinterConnection, PrinterCredential, PrinterListener};
use tiller_server::{App, Ended, Host, Limits, Registry, ServerError, WayOut, serve};
use tiller_sim::{Arrival, Simulator};
use tiller_store::{Bounds, Store};
use tokio::{
    net::{TcpListener, TcpSocket},
    runtime::Runtime,
    sync::oneshot,
    task::JoinHandle,
    time::timeout,
};
use tokio_rustls::rustls::RootCertStore;

use crate::{ffmpeg::install_ffmpeg, services::Services};

pub const PATIENCE: Duration = Duration::from_secs(8);

const NOBODY_LISTENS: &str = "127.0.0.1:1";
const KLIPPY: &str = "klippy.sock";
const COMPUTER: &str = "computer";
const PROGRAMS: &str = "programs";
const CAMERAS_LINGER: Duration = Duration::from_millis(200);
const A_MOMENT: Duration = Duration::from_millis(10);
const SIMULATED_STEP: Duration = Duration::from_millis(250);

pub struct Bench {
    pub klipper: Simulator,
    pub services: Option<Services>,
    address: SocketAddr,
    server: Option<Server>,
    _port_held_while_the_server_is_away: TcpSocket,
    kind: Kind,
    home: TempDir,
    runtime: Runtime,
}

#[derive(Clone, Copy, Default)]
pub struct Kind {
    pub forces_logins: bool,
    pub has_a_computer: bool,
    pub webrtc_streamer: Option<SocketAddr>,
    pub mjpeg_streamer: Option<SocketAddr>,
    pub has_a_silent_plug: bool,
    pub way_out: Outside,
    pub services_at: Option<SocketAddr>,
    pub ffmpeg: Option<Ffmpeg>,
    pub longest_extrusion: Option<f64>,
    pub round_bed: Option<f64>,
    pub probe: ProbeKind,
    pub cloudflare_host: Option<&'static str>,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum ProbeKind {
    #[default]
    Usual,
    None,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Outside {
    #[default]
    OutOfReach,
    Reachable,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Ffmpeg {
    Pretended,
    Real,
}

struct Server {
    stop: oneshot::Sender<()>,
    serving: JoinHandle<Result<Ended, ServerError>>,
}

pub struct Phone {
    pub printer: Arc<PrinterConnection>,
    pub heard: Receiver<Vec<PrinterArea>>,
}

pub struct Telling(Sender<Vec<PrinterArea>>);

impl Telling {
    pub fn new(tell: Sender<Vec<PrinterArea>>) -> Self {
        Self(tell)
    }
}

pub struct Deaf;

impl PrinterListener for Deaf {
    fn changed(&self, _: Vec<PrinterArea>) {}
}

impl PrinterListener for Telling {
    fn changed(&self, areas: Vec<PrinterArea>) {
        let _the_test_may_be_over = self.0.send(areas);
    }
}

impl Bench {
    pub fn start() -> Self {
        Self::of(Kind::default())
    }

    pub fn of(kind: Kind) -> Self {
        Self::on(Runtime::new().unwrap(), kind, None)
    }

    pub fn with_services() -> Self {
        let runtime = Runtime::new().unwrap();
        let services = runtime.block_on(Services::start());
        let kind = Kind {
            services_at: Some(services.address),
            ..Kind::default()
        };

        Self::on(runtime, kind, Some(services))
    }

    fn on(runtime: Runtime, kind: Kind, services: Option<Services>) -> Self {
        let home = tempfile::tempdir().unwrap();
        let gcodes = home.path().join("data/gcodes");

        fs::create_dir_all(&gcodes).unwrap();

        if kind.has_a_computer {
            build_a_computer(home.path());
        }

        match kind.ffmpeg {
            Some(Ffmpeg::Pretended) => install_ffmpeg(&home.path().join(PROGRAMS)),
            Some(Ffmpeg::Real) => use_the_real_ffmpeg(&home.path().join(PROGRAMS)),
            None => {}
        }

        let port = TcpSocket::new_v4().unwrap();

        port.set_reuseaddr(true).unwrap();
        port.bind("127.0.0.1:0".parse().unwrap()).unwrap();

        let address = port.local_addr().unwrap();
        let (klipper, server) = runtime.block_on(async {
            let klipper =
                Simulator::start(home.path().join(KLIPPY), gcodes, Arrival::Ready).unwrap();

            if kind.longest_extrusion.is_some()
                || kind.round_bed.is_some()
                || kind.probe == ProbeKind::None
            {
                if let Some(longest) = kind.longest_extrusion {
                    klipper.allow_extrusions_of(longest).unwrap();
                }

                if let Some(radius) = kind.round_bed {
                    klipper.round_the_bed(radius).unwrap();
                }

                if kind.probe == ProbeKind::None {
                    klipper.without_probe().unwrap();
                }

                klipper.vanish().unwrap();
                klipper.come_back(Arrival::Ready).unwrap();
            }

            let server = Server::start(home.path(), address, kind).await;

            (klipper, server)
        });

        Self {
            klipper,
            services,
            address,
            server: Some(server),
            _port_held_while_the_server_is_away: port,
            kind,
            home,
            runtime,
        }
    }

    pub fn address(&self) -> SocketAddr {
        self.address
    }

    pub fn keep_lights(&self, settings: &Value) {
        assert!(self.server.is_none(), "the server holds its store");

        let data = self.home.path().join("data");
        let end = Instant::now() + PATIENCE;

        let store = loop {
            match Store::open(&data, Bounds::default()) {
                Ok(store) => break store,
                Err(still_held) => assert!(Instant::now() < end, "{still_held}"),
            }

            std::thread::sleep(A_MOMENT);
        };

        store.keep_lights(settings).unwrap();
    }

    pub fn gcodes_path(&self) -> PathBuf {
        self.home.path().join("data/gcodes")
    }

    pub fn write_gcode(&self, name: &str, gcode: &str) {
        fs::write(self.gcodes_path().join(name), gcode).unwrap();
    }

    pub fn phone(&self) -> Phone {
        self.phone_that_knows(None)
    }

    pub fn phone_that_knows(&self, likeness: Option<String>) -> Phone {
        let (tell, heard) = channel();

        Phone {
            printer: self.connection_to_one_like(likeness, Box::new(Telling(tell))),
            heard,
        }
    }

    pub fn phone_with(&self, credential: Arc<PrinterCredential>) -> Phone {
        let (tell, heard) = channel();
        let printer = PrinterConnection::new(
            "Shed".to_owned(),
            self.address.to_string(),
            None,
            Some(credential),
            None,
            None,
            Box::new(Telling(tell)),
        )
        .unwrap();

        Phone { printer, heard }
    }

    pub fn connection(&self, listener: Box<dyn PrinterListener>) -> Arc<PrinterConnection> {
        self.connection_to_one_like(None, listener)
    }

    pub fn connection_to_one_like(
        &self,
        likeness: Option<String>,
        listener: Box<dyn PrinterListener>,
    ) -> Arc<PrinterConnection> {
        PrinterConnection::new(
            "Shed".to_owned(),
            self.address.to_string(),
            None,
            None,
            None,
            likeness,
            listener,
        )
        .unwrap()
    }

    pub fn add_user(&self, name: &str, password: &str) {
        self.post(
            "/access/user",
            None,
            &serde_json::json!({"username": name, "password": password}),
        );
    }

    pub fn add_another_user(&self, known: (&str, &str), name: &str, password: &str) {
        let signed_in = self.post(
            "/access/login",
            None,
            &serde_json::json!({"username": known.0, "password": known.1}),
        );
        let token = signed_in["result"]["token"].as_str().unwrap();

        self.post(
            "/access/user",
            Some(token),
            &serde_json::json!({"username": name, "password": password}),
        );
    }

    pub fn keep_for_another_app(&self, namespace: &str, key: &str, value: Value) {
        self.post(
            "/server/database/item",
            None,
            &serde_json::json!({"namespace": namespace, "key": key, "value": value}),
        );
    }

    pub fn add_camera_of_another_streamer(&self, name: &str) {
        self.post(
            "/server/webcams/item",
            None,
            &serde_json::json!({
                "name": name,
                "stream_url": "/webcam/?action=stream",
                "snapshot_url": "/webcam/?action=snapshot",
            }),
        );
    }

    pub fn write_film(&self, name: &str) {
        let films = self.home.path().join("data/timelapse");

        fs::create_dir_all(&films).unwrap();
        fs::write(films.join(name), "a film").unwrap();
    }

    pub fn get(&self, path: &str) -> String {
        let mut stream = TcpStream::connect(self.address).unwrap();

        write!(
            stream,
            "GET {path} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n\r\n",
            self.address
        )
        .unwrap();

        let mut answer = String::new();

        stream.read_to_string(&mut answer).unwrap();

        assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");

        answer
    }

    pub fn post(&self, path: &str, token: Option<&str>, body: &Value) -> Value {
        let authorization = token.map_or_else(String::new, |token| {
            format!("Authorization: Bearer {token}\r\n")
        });
        let body = body.to_string();
        let mut stream = TcpStream::connect(self.address).unwrap();

        write!(
            stream,
            "POST {path} HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\n{authorization}\
             Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
            self.address,
            body.len()
        )
        .unwrap();

        let mut answer = String::new();

        stream.read_to_string(&mut answer).unwrap();

        assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");

        let (_head, body) = answer.split_once("\r\n\r\n").unwrap();

        serde_json::from_str(body).unwrap()
    }

    pub fn server_leaves(&mut self) {
        let Server { stop, serving } = self.server.take().unwrap();

        stop.send(()).unwrap();
        self.runtime
            .block_on(async { timeout(PATIENCE, serving).await })
            .unwrap()
            .unwrap()
            .unwrap();
    }

    pub fn server_returns(&mut self) {
        let server =
            self.runtime
                .block_on(Server::start(self.home.path(), self.address, self.kind));

        self.server = Some(server);
    }

    pub fn until(&self, what: &str, holds: impl Fn() -> bool) {
        let end = Instant::now() + PATIENCE;

        while !holds() {
            assert!(Instant::now() < end, "never came: {what}");

            self.klipper.advance(SIMULATED_STEP).unwrap();
            std::thread::sleep(A_MOMENT);
        }
    }

    pub fn klipper_hears(&self, script: &str) {
        self.klipper_shows(script, |klipper| {
            klipper.scripts().iter().any(|heard| heard.contains(script))
        });
    }

    pub fn klipper_is_stopped(&self) {
        self.klipper_shows("a shutdown", |klipper| {
            klipper
                .status()
                .raw("webhooks")
                .is_some_and(|webhooks| webhooks["state"] == "shutdown")
        });
    }

    fn klipper_shows(&self, what: &str, holds: impl Fn(&Simulator) -> bool) {
        let shown = self.klipper.until(holds);

        self.runtime
            .block_on(async { timeout(PATIENCE, shown).await })
            .unwrap_or_else(|_| panic!("Klipper never showed {what}"));
    }

    pub fn reported(&self, object: &str, field: &str) -> Value {
        self.klipper.status().raw(object).unwrap()[field].clone()
    }
}

impl Server {
    async fn start(home: &Path, address: SocketAddr, kind: Kind) -> Self {
        let mut config = Config::default();

        config.files.data = Some(home.join("data"));
        config.files.klipper = Some(home.join("klipper"));
        config.klippy.socket = Some(home.join(KLIPPY));
        config.access.force_logins = kind.forces_logins;

        if let Some(streamer) = kind.webrtc_streamer {
            config.cameras.paths = serde_json::from_value(
                json!({"/webrtc": {"port": streamer.port(), "path": "/webrtc"}}),
            )
            .unwrap();
        }

        if let Some(streamer) = kind.mjpeg_streamer {
            config.cameras.paths = serde_json::from_value(
                json!({"/webcam": {"port": streamer.port(), "path": "/webcam"}}),
            )
            .unwrap();
        }

        if kind.has_a_computer {
            config.cameras.programs = Some(home.join(PROGRAMS));
            config.updates.system_packages = false;
        }

        if kind.has_a_silent_plug {
            let plug = json!({"type": "tasmota", "address": NOBODY_LISTENS});

            config
                .power
                .insert("plug".to_owned(), serde_json::from_value(plug).unwrap());
        }

        if let Some(host) = kind.cloudflare_host {
            config.cloudflare = Some(
                serde_json::from_value(json!({
                    "team": "workshop",
                    "audience": "aud1",
                    "host": host,
                }))
                .unwrap(),
            );
        }

        let mut limits = Limits::default();

        limits.cameras.linger = CAMERAS_LINGER;

        if let Some(services) = kind.services_at {
            Services::configure(services, &mut config);
            limits.sensor_every = A_MOMENT;
            limits.sensor_poll_at_most = Some(Duration::from_millis(20));
        }

        let app = timeout(PATIENCE, async {
            loop {
                let host = host_on(home, kind);
                let host = if kind.way_out == Outside::Reachable {
                    host.with_way_out(WayOut::Internet)
                } else {
                    host
                };

                match App::assemble_on(host, config.clone(), Registry::default(), limits.clone()) {
                    Ok(app) => return app,
                    Err(_the_store_is_not_let_go_of_yet) => tokio::time::sleep(A_MOMENT).await,
                }
            }
        })
        .await
        .unwrap();
        let listener = TcpListener::bind(address).await.unwrap();

        let (stop, stopped) = oneshot::channel();
        let serving = tokio::spawn(serve(app, listener, async {
            let _asked_or_dropped = stopped.await;
        }));

        Self { stop, serving }
    }
}

fn host_on(home: &Path, kind: Kind) -> Host {
    if kind.services_at.is_some() {
        return Host::new(Machine::absent()).with_way_out(WayOut::Only {
            address: "127.0.0.1:9".parse().unwrap(),
            authorities: Arc::new(RootCertStore::empty()),
        });
    }

    if !kind.has_a_computer {
        return Host::new(Machine::absent());
    }

    let start = Moment {
        unix: 0.0,
        since_start: Duration::ZERO,
    };
    let machine = Machine::new(
        home.join(COMPUTER),
        NoKernel,
        NoServiceManager,
        Vec::new(),
        start,
    );

    Host::new(machine)
        .without_the_usual_programs()
        .with_programs_at(Priority::Inherited)
}

fn use_the_real_ffmpeg(programs: &Path) {
    let real = the_real_ffmpeg().expect("a test that needs ffmpeg asks for it first");
    let ffmpeg = programs.join("ffmpeg");

    fs::remove_file(&ffmpeg).unwrap();
    symlink(real, ffmpeg).unwrap();
}

pub fn the_real_ffmpeg() -> Option<PathBuf> {
    env::split_paths(&env::var_os("PATH")?)
        .map(|folder| folder.join("ffmpeg"))
        .find(|program| program.is_file())
}

fn build_a_computer(home: &Path) {
    let proc = home.join(COMPUTER).join("proc");
    let ffmpeg = home.join(PROGRAMS).join("ffmpeg");

    fs::create_dir_all(proc.join("self")).unwrap();
    fs::create_dir_all(home.join(PROGRAMS)).unwrap();

    fs::write(proc.join("stat"), "cpu 100 0 100 800\ncpu0 100 0 100 800\n").unwrap();
    fs::write(
        proc.join("meminfo"),
        "MemTotal: 4000000 kB\nMemAvailable: 3000000 kB\n",
    )
    .unwrap();
    fs::write(&ffmpeg, "#!/bin/sh\necho ffmpeg version 7.1\n").unwrap();
    fs::set_permissions(&ffmpeg, fs::Permissions::from_mode(0o755)).unwrap();
}

impl Phone {
    pub fn connected(bench: &Bench) -> Self {
        let phone = bench.phone();

        phone.printer.connect().unwrap();
        phone.hears_of_everything_once();
        phone.hears("a printer that is ready", |printer| {
            printer.standing().headline == "Ready"
        });
        phone
    }

    pub fn until_told(&self, mut holds: impl FnMut() -> bool) {
        while !holds() {
            self.heard.recv_timeout(PATIENCE).unwrap();
        }
    }

    pub fn hears(&self, what: &str, holds: impl Fn(&PrinterConnection) -> bool) {
        while !holds(&self.printer) {
            self.heard.recv_timeout(PATIENCE).unwrap_or_else(|_| {
                panic!(
                    "the phone was never told of {what}, only of {:?}",
                    self.printer.standing()
                )
            });
        }
    }

    fn hears_of_everything_once(&self) {
        self.hears_of(PrinterArea::Notices);
    }

    pub fn hears_of(&self, area: PrinterArea) {
        while !self.heard.recv_timeout(PATIENCE).unwrap().contains(&area) {}
    }

    pub fn sees_in_time(
        &self,
        bench: &Bench,
        what: &str,
        holds: impl Fn(&PrinterConnection) -> bool,
    ) {
        let end = Instant::now() + PATIENCE;

        while !holds(&self.printer) {
            assert!(Instant::now() < end, "the phone was never told of {what}");

            bench.klipper.advance(SIMULATED_STEP).unwrap();

            let _one_step_may_change_nothing = self.heard.recv_timeout(A_MOMENT);
        }
    }
}
