use std::{
    fs,
    io::{Read, Write},
    net::{SocketAddr, TcpStream},
    path::Path,
    sync::{
        Arc,
        mpsc::{Receiver, Sender, channel},
    },
    time::{Duration, Instant},
};

use serde_json::Value;
use tempfile::TempDir;
use tiller_config::Config;
use tiller_mobile::{PrinterArea, PrinterConnection, PrinterListener};
use tiller_server::{App, Ended, Limits, Registry, ServerError, serve};
use tiller_sim::{Arrival, Simulator};
use tokio::{
    net::{TcpListener, TcpSocket},
    runtime::Runtime,
    sync::oneshot,
    task::JoinHandle,
    time::timeout,
};

pub const PATIENCE: Duration = Duration::from_secs(8);

const KLIPPY: &str = "klippy.sock";
const A_MOMENT: Duration = Duration::from_millis(10);
const SIMULATED_STEP: Duration = Duration::from_millis(250);

pub struct Bench {
    pub klipper: Simulator,
    address: SocketAddr,
    server: Option<Server>,
    _port_held_while_the_server_is_away: TcpSocket,
    forces_logins: bool,
    home: TempDir,
    runtime: Runtime,
}

struct Server {
    stop: oneshot::Sender<()>,
    serving: JoinHandle<Result<Ended, ServerError>>,
}

pub struct Phone {
    pub printer: Arc<PrinterConnection>,
    pub heard: Receiver<Vec<PrinterArea>>,
}

struct Telling(Sender<Vec<PrinterArea>>);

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
        Self::with_logins(false)
    }

    pub fn with_logins(forces_logins: bool) -> Self {
        let runtime = Runtime::new().unwrap();
        let home = tempfile::tempdir().unwrap();
        let gcodes = home.path().join("data/gcodes");

        fs::create_dir_all(&gcodes).unwrap();

        let port = TcpSocket::new_v4().unwrap();

        port.set_reuseaddr(true).unwrap();
        port.bind("127.0.0.1:0".parse().unwrap()).unwrap();

        let address = port.local_addr().unwrap();
        let (klipper, server) = runtime.block_on(async {
            let klipper =
                Simulator::start(home.path().join(KLIPPY), gcodes, Arrival::Ready).unwrap();
            let server = Server::start(home.path(), address, forces_logins).await;

            (klipper, server)
        });

        Self {
            klipper,
            address,
            server: Some(server),
            _port_held_while_the_server_is_away: port,
            forces_logins,
            home,
            runtime,
        }
    }

    pub fn write_gcode(&self, name: &str, gcode: &str) {
        fs::write(self.home.path().join("data/gcodes").join(name), gcode).unwrap();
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
            likeness,
            listener,
        )
        .unwrap()
    }

    pub fn add_user(&self, name: &str, password: &str) {
        let body = serde_json::json!({"username": name, "password": password}).to_string();
        let mut stream = TcpStream::connect(self.address).unwrap();

        write!(
            stream,
            "POST /access/user HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\n\
             Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
            self.address,
            body.len()
        )
        .unwrap();

        let mut answer = String::new();

        stream.read_to_string(&mut answer).unwrap();

        assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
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
        let server = self.runtime.block_on(Server::start(
            self.home.path(),
            self.address,
            self.forces_logins,
        ));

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
    async fn start(home: &Path, address: SocketAddr, forces_logins: bool) -> Self {
        let mut config = Config::default();

        config.files.data = Some(home.join("data"));
        config.files.klipper = Some(home.join("klipper"));
        config.klippy.socket = Some(home.join(KLIPPY));
        config.access.force_logins = forces_logins;

        let app = timeout(PATIENCE, async {
            loop {
                match App::assemble(config.clone(), Registry::default(), Limits::default()) {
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
