use std::{
    collections::{HashMap, HashSet},
    convert::Infallible,
    fs,
    future::pending,
    path::PathBuf,
    process,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use parking_lot::Mutex;
use serde_json::{Value, json};
use tempfile::TempDir;
use tiller_machine::{
    AllowedServices, Answer, Deed, Kernel, Machine, MachineError, Moment, PowerAction, Service,
    ServiceAction, ServiceManager, Unit,
};
use tiller_protocol::{KlippyState, calls::machine::ServiceState, objects::JobState};
use tiller_server::{Host, Limits};
use tiller_sim::Arrival;
use tokio::{
    sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel},
    time::{sleep, timeout},
};

use crate::printer::bench::{Bench, Client, PATIENCE};

pub const RESTART: &str = "machine.services.restart";
pub const STOP: &str = "machine.services.stop";
pub const START: &str = "machine.services.start";
pub const DONE: &str = "ok";

const UNITS: [&str; 6] = [
    "crowsnest",
    "klipper",
    "klipper-2",
    "klipper_mcu",
    "ssh",
    "tillerd@pi",
];
const EVERY_READING: [&str; 7] = [
    "machine.system_info",
    "machine.proc_stats",
    "machine.sudo.info",
    "machine.peripherals.usb",
    "machine.peripherals.serial",
    "machine.peripherals.video",
    "machine.peripherals.canbus",
];

#[derive(Clone, Default)]
struct CountingKernel {
    samples: Arc<AtomicUsize>,
}

impl Kernel for CountingKernel {
    fn time_on_processors(&self) -> Duration {
        self.samples.fetch_add(1, Ordering::Relaxed);

        Duration::ZERO
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hang {
    Before(ServiceAction),
    After(ServiceAction),
}

#[derive(Default)]
pub struct Services {
    pub hangs: Option<Hang>,
    pub is_hanging: bool,
    pub cannot_start: bool,
    pub never_stop: bool,
    pub watched: Option<PathBuf>,
    pub taken_at_a_stop: Option<PathBuf>,
    pub seen: Vec<Vec<String>>,
    pub at_klippers_restart: Option<Box<dyn Fn() + Send>>,
    stopping: HashSet<String>,
    stopped: HashSet<String>,
    started: usize,
}

impl Services {
    fn act(&mut self, action: ServiceAction, service: &str) {
        if let Some(folder) = &self.watched {
            let mut names = fs::read_dir(folder)
                .unwrap()
                .map(|entry| entry.unwrap().file_name().into_string().unwrap())
                .collect::<Vec<_>>();

            names.sort();
            self.seen.push(names);
        }

        if action == ServiceAction::Stop && self.never_stop {
            self.stopping.insert(service.to_owned());
        } else if action == ServiceAction::Stop {
            self.stopped.insert(service.to_owned());

            if let Some(taken) = &self.taken_at_a_stop {
                fs::remove_file(taken).unwrap();
            }
        } else if action == ServiceAction::Start {
            self.stopping.remove(service);

            if self.stopped.remove(service) {
                self.started += 1;
            }
        } else if (action, service) == (ServiceAction::Restart, "klipper")
            && let Some(restart) = &self.at_klippers_restart
        {
            restart();
        }
    }

    fn state_of(&self, service: &str) -> (&'static str, &'static str) {
        if self.stopped.contains(service) {
            ("inactive", "dead")
        } else if self.stopping.contains(service) {
            ("deactivating", "stop-sigterm")
        } else {
            ("active", "running")
        }
    }

    pub fn runs(&self, service: &str) -> bool {
        self.state_of(service).0 == "active"
    }

    fn hangs_here(&mut self, place: Hang) -> bool {
        let hangs = self.hangs == Some(place);

        self.is_hanging |= hangs;
        hangs
    }
}

#[derive(Clone)]
struct PretendManager {
    done: Arc<Mutex<Vec<String>>>,
    services: Arc<Mutex<Services>>,
    changes: Arc<Mutex<Option<UnboundedReceiver<Unit>>>>,
    refuses: bool,
}

fn unit(name: &str, active_state: &str, sub_state: &str) -> Unit {
    Unit {
        name: name.to_owned(),
        state: ServiceState {
            active_state: active_state.to_owned(),
            sub_state: sub_state.to_owned(),
        },
    }
}

impl ServiceManager for PretendManager {
    fn loaded<'a>(&'a self, allowed: &'a AllowedServices) -> Answer<'a, Vec<Unit>> {
        Box::pin(async {
            Ok(UNITS
                .into_iter()
                .filter(|name| allowed.kind_of(name).is_some())
                .map(|name| {
                    let (active_state, sub_state) = self.services.lock().state_of(name);

                    unit(name, active_state, sub_state)
                })
                .collect())
        })
    }

    fn follow<'a>(
        &'a self,
        _allowed: &'a AllowedServices,
        tell: &'a (dyn Fn(Unit) + Send + Sync),
    ) -> Answer<'a, Infallible> {
        Box::pin(async {
            let changes = self.changes.lock().take();

            tell(unit("klipper", "active", "running"));

            if let Some(mut changes) = changes {
                while let Some(change) = changes.recv().await {
                    tell(change);
                }
            }

            pending().await
        })
    }

    fn last_run<'a>(&'a self, _service: &'a Service) -> Answer<'a, String> {
        Box::pin(async { Ok(format!("run {}", self.services.lock().started)) })
    }

    fn act<'a>(&'a self, action: ServiceAction, service: &'a Service) -> Answer<'a, ()> {
        Box::pin(async move {
            if self.refuses {
                return Err(MachineError::NotPermitted {
                    deed: Deed::Service(action, service.clone()),
                });
            }

            if self.services.lock().hangs_here(Hang::Before(action)) {
                pending::<()>().await;
            }

            self.done.lock().push(format!("{action} {}", service.name));

            if action == ServiceAction::Start && self.services.lock().cannot_start {
                return Err(MachineError::Refused {
                    deed: Deed::Service(action, service.clone()),
                    reason: "Unit is masked.".to_owned(),
                });
            }

            self.services.lock().act(action, &service.name);

            if self.services.lock().hangs_here(Hang::After(action)) {
                pending::<()>().await;
            }

            Ok(())
        })
    }

    fn power(&self, action: PowerAction) -> Answer<'_, ()> {
        Box::pin(async move {
            self.done.lock().push(action.to_string());

            Ok(())
        })
    }

    fn may_power(&self) -> Answer<'_, bool> {
        Box::pin(async { Ok(!self.refuses) })
    }

    fn virtualization(&self) -> Answer<'_, String> {
        Box::pin(async { Ok(String::new()) })
    }
}

pub struct Computer {
    root: TempDir,
    done: Arc<Mutex<Vec<String>>>,
    pub services: Arc<Mutex<Services>>,
    kernel: CountingKernel,
    manager: PretendManager,
    changes: UnboundedSender<Unit>,
}

impl Computer {
    pub fn build(refuses: bool) -> (Self, Host) {
        let root = tempfile::tempdir().unwrap();
        let (changes, incoming) = unbounded_channel();
        let manager = PretendManager {
            done: Arc::default(),
            services: Arc::default(),
            changes: Arc::new(Mutex::new(Some(incoming))),
            refuses,
        };

        let computer = Self {
            root,
            done: Arc::clone(&manager.done),
            services: Arc::clone(&manager.services),
            kernel: CountingKernel::default(),
            manager,
            changes,
        };

        computer.write("proc/self/cgroup", "0::/system.slice/tillerd@pi.service\n");
        computer.write(
            &format!("proc/{}/cgroup", process::id()),
            "0::/system.slice/klipper.service\n",
        );
        computer.boots("first boot");
        computer.throttle("0");

        let host = computer.host();

        (computer, host)
    }

    pub fn host(&self) -> Host {
        let start = Moment {
            unix: 0.0,
            since_start: Duration::ZERO,
        };

        Host::new(Machine::new(
            self.root.path(),
            self.kernel.clone(),
            self.manager.clone(),
            Vec::new(),
            start,
        ))
    }

    pub fn boots(&self, id: &str) {
        self.write("proc/sys/kernel/random/boot_id", id);
    }

    pub fn somebody(&self, action: ServiceAction, service: &str) {
        self.services.lock().act(action, service);
    }

    pub fn write(&self, path: &str, text: &str) {
        let path = self.root.path().join(path);

        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn throttle(&self, bits: &str) {
        self.write(
            "sys/bus/platform/drivers/raspberrypi-firmware/soc/get_throttled",
            bits,
        );
    }

    pub fn forget(&self, path: &str) {
        fs::remove_dir_all(self.root.path().join(path)).unwrap();
    }

    pub fn done(&self) -> Vec<String> {
        self.done.lock().clone()
    }

    pub async fn does(&self, deed: &str) {
        let is_done = timeout(PATIENCE, async {
            while !self.done().iter().any(|done| done == deed) {
                sleep(Duration::from_millis(5)).await;
            }
        });

        assert!(is_done.await.is_ok(), "nobody asked to {deed}");
    }
}

pub async fn bench_on(host: Host) -> Bench {
    let limits = Limits {
        sample_every: Duration::from_millis(10),
        rest_before_power: Duration::from_millis(50),
        ..Limits::default()
    };
    let bench = Bench::start_on(host, Arrival::Ready, limits).await;

    bench.reaches(KlippyState::Ready).await;
    bench
}

pub fn of(service: &str) -> Value {
    json!({"service": service})
}

#[tokio::test]
async fn klippers_service_and_the_power_are_left_alone_during_a_print() {
    let (computer, host) = Computer::build(false);
    let bench = bench_on(host).await;
    let mut client = bench.connect().await;

    bench.write_long_print("long.gcode");
    client
        .ask("printer.print.start", json!({"filename": "long.gcode"}))
        .await
        .unwrap();
    bench.advance(5.0);
    bench.sees_job(JobState::Printing).await;

    let refusal = Err((
        400,
        "Refused during a print: long.gcode is printing".to_owned(),
    ));

    for method in [START, STOP, RESTART] {
        for name in ["klipper", "klipper.service"] {
            assert_eq!(client.ask(method, of(name)).await, refusal, "{method}");
        }
    }

    for method in [
        "machine.shutdown",
        "machine.reboot",
        "machine.peripherals.canbus",
    ] {
        assert_eq!(client.ask(method, json!({})).await, refusal, "{method}");
    }

    assert_eq!(bench.post("/machine/reboot", &json!({})).await.0, 400);
    assert_eq!(computer.done(), Vec::<String>::new());
    assert_eq!(client.ask(RESTART, of("crowsnest")).await, Ok(json!(DONE)));
    assert_eq!(computer.done(), ["restart crowsnest"]);
}

#[tokio::test]
async fn without_a_print_klipper_and_the_power_answer() {
    let (computer, host) = Computer::build(false);
    let bench = bench_on(host).await;
    let mut client = bench.connect().await;

    for (method, params) in [
        (STOP, of("klipper")),
        (RESTART, of("moonraker")),
        ("machine.reboot", json!({})),
        ("machine.shutdown", json!({})),
    ] {
        assert_eq!(client.ask(method, params).await, Ok(json!(DONE)));
    }

    assert_eq!(
        computer.done(),
        [
            "stop klipper",
            "restart tillerd@pi",
            "restart this computer",
            "shut this computer down",
        ]
    );
}

#[tokio::test]
async fn klipper_can_be_started_once_it_is_gone() {
    let (computer, host) = Computer::build(false);
    let bench = bench_on(host).await;
    let mut client = bench.connect().await;

    bench.simulator.vanish().unwrap();
    bench.reaches(KlippyState::Disconnected).await;

    assert_eq!(client.ask(START, of("klipper")).await, Ok(json!(DONE)));
    assert_eq!(computer.done(), ["start klipper"]);
}

#[tokio::test]
async fn a_service_outside_the_list_is_refused_over_every_transport() {
    let (computer, host) = Computer::build(false);
    let bench = bench_on(host).await;
    let mut client = bench.connect().await;

    for method in [START, STOP, RESTART] {
        assert_eq!(
            client.ask(method, of("ssh")).await,
            Err((400, "Service 'ssh' not allowed".to_owned()))
        );
    }

    let (status, reply) = bench
        .post("/machine/services/stop?service=ssh", &json!({}))
        .await;
    let info = client.ask("machine.system_info", json!({})).await.unwrap();

    assert_eq!(status, 400);
    assert_eq!(reply["error"]["message"], "Service 'ssh' not allowed");
    assert_eq!(
        bench.get("/machine/services/stop?service=klipper").await.0,
        405
    );
    assert_eq!(bench.get("/machine/reboot").await.0, 405);
    assert_eq!(
        info["system_info"]["available_services"],
        json!([
            "crowsnest",
            "klipper",
            "klipper-2",
            "klipper_mcu",
            "tillerd@pi"
        ])
    );
    assert_eq!(
        info["system_info"]["instance_ids"],
        json!({"moonraker": "tillerd@pi", "klipper": "klipper"})
    );
    assert_eq!(computer.done(), Vec::<String>::new());
}

#[tokio::test]
async fn what_polkit_forbids_is_explained_and_warned_about() {
    let (_computer, host) = Computer::build(true);
    let bench = bench_on(host).await;
    let mut client = bench.connect().await;

    let (code, words) = client.ask(RESTART, of("klipper")).await.unwrap_err();

    client.hears("notify_proc_stat_update").await;

    let info = client.ask("server.info", json!({})).await.unwrap();
    let warnings = info["warnings"].as_array().unwrap();

    assert_eq!(code, 403);
    assert!(words.contains("/usr/share/polkit-1/rules.d/tillerd.rules"));
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].as_str().unwrap().contains("polkit"));
}

#[tokio::test]
async fn the_load_is_told_only_while_someone_listens() {
    let (computer, host) = Computer::build(false);
    let bench = bench_on(host).await;
    let samples = || computer.kernel.samples.load(Ordering::Relaxed);
    let before = samples();

    sleep(Duration::from_millis(100)).await;

    assert_eq!(samples(), before);

    let mut client = bench.connect().await;

    let told = client.hears("notify_proc_stat_update").await;

    assert_eq!(told[0]["websocket_connections"], 1);
    assert_eq!(told[0]["moonraker_stats"]["cpu_usage"], 0.0);
    assert_eq!(told[0]["cpu_temp"], Value::Null);

    client.leave().await;

    while bench.app.connections().count() > 0 {
        sleep(Duration::from_millis(5)).await;
    }

    sleep(Duration::from_millis(50)).await;

    let after = samples();

    sleep(Duration::from_millis(100)).await;

    assert_eq!(samples(), after);
}

#[tokio::test]
async fn throttling_is_told_when_it_begins_and_changes() {
    let (computer, host) = Computer::build(false);
    let bench = bench_on(host).await;
    let mut client = bench.connect().await;

    client.hears("notify_proc_stat_update").await;
    computer.throttle("50005");

    assert_eq!(
        client.hears("notify_cpu_throttled").await[0]["bits"],
        0x50005
    );

    computer.throttle("50000");

    assert_eq!(
        client.hears("notify_cpu_throttled").await[0]["flags"],
        json!(["Previously Under-Volted", "Previously Throttled"])
    );
}

#[tokio::test]
async fn a_change_of_a_service_is_told_and_the_state_it_was_met_in_is_not() {
    let (computer, host) = Computer::build(false);
    let bench = bench_on(host).await;
    let mut client = bench.connect().await;

    for (active_state, sub_state) in [("active", "running"), ("deactivating", "stop-sigterm")] {
        computer
            .changes
            .send(unit("klipper", active_state, sub_state))
            .unwrap();
    }

    assert_eq!(
        client.hears("notify_service_state_changed").await,
        json!([{"klipper": {"active_state": "deactivating", "sub_state": "stop-sigterm"}}])
    );
}

#[tokio::test]
async fn a_computer_that_tells_nothing_still_answers_every_reading() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;

    let mut replies = HashMap::new();

    for method in EVERY_READING {
        let path = format!("/{}", method.replace('.', "/"));
        let reply = client.ask(method, json!({})).await.unwrap();

        assert_eq!(bench.get(&path).await.0, 200, "{path}");

        replies.insert(method, reply);
    }

    assert_eq!(
        replies["machine.proc_stats"]["throttled_state"],
        Value::Null
    );
    assert_eq!(
        replies["machine.peripherals.video"],
        json!({"v4l2_devices": [], "libcamera_devices": []})
    );
    assert_eq!(
        replies["machine.system_info"]["system_info"]["provider"],
        "none"
    );
    assert_eq!(client.ask(START, of("klipper")).await.unwrap_err().0, 503);
    assert_eq!(
        client.ask("machine.reboot", json!({})).await.unwrap_err().0,
        503
    );
}

pub const REBOOT_FROM_A_MACRO: &str = "CALL_REMOTE_METHOD METHOD=reboot_machine";
const WAITING: &str = "tiller.power.waiting";
const CALL_OFF: &str = "tiller.power.call_off";
const POWER_CHANGED: &str = "notify_tiller_power_waiting_changed";
const PUT_OFF: &str = "// A macro asked to restart this computer. That is done once the print of \
                       end.gcode has ended.";

pub async fn hears_line(client: &mut Client, beginning: &str) {
    while !client.hears("notify_gcode_response").await[0]
        .as_str()
        .unwrap()
        .starts_with(beginning)
    {}
}

fn write_a_print_that_ends_in_a_reboot(bench: &Bench) {
    bench.write_gcode(
        "end.gcode",
        &format!("G28\nG1 X200 F300\n{REBOOT_FROM_A_MACRO}\nTURN_OFF_HEATERS\nG1 X0\nG1 X200\n"),
    );
}

async fn printed_until_the_reboot_is_put_off(host: Host) -> (Bench, Client) {
    let bench = bench_on(host).await;
    let client = print_until_the_reboot_is_put_off(&bench).await;

    (bench, client)
}

async fn print_until_the_reboot_is_put_off(bench: &Bench) -> Client {
    let mut client = bench.connect().await;

    write_a_print_that_ends_in_a_reboot(bench);
    client
        .ask("printer.print.start", json!({"filename": "end.gcode"}))
        .await
        .unwrap();
    bench.advance(10.0);
    bench.sees_job(JobState::Printing).await;
    bench.advance(60.0);
    hears_line(&mut client, PUT_OFF).await;

    client
}

#[tokio::test]
async fn a_macro_powers_the_computer_when_nothing_is_printed() {
    let (computer, host) = Computer::build(false);
    let bench = bench_on(host).await;
    let mut client = bench.connect().await;

    client.run(REBOOT_FROM_A_MACRO).await.unwrap();
    computer.does("restart this computer").await;
    client
        .run("CALL_REMOTE_METHOD METHOD=shutdown_machine")
        .await
        .unwrap();
    computer.does("shut this computer down").await;

    assert_eq!(
        computer.done(),
        ["restart this computer", "shut this computer down"]
    );
}

#[tokio::test]
async fn a_macro_at_the_end_of_a_print_powers_the_computer_once_the_print_is_over() {
    let (computer, host) = Computer::build(false);
    let (bench, _client) = printed_until_the_reboot_is_put_off(host).await;

    bench.sees_job(JobState::Printing).await;
    sleep(Duration::from_millis(150)).await;

    assert_eq!(computer.done(), Vec::<String>::new());

    bench.advance(300.0);
    bench.sees_job(JobState::Complete).await;
    computer.does("restart this computer").await;
}

async fn cancel_and_print_another(bench: &Bench, client: &mut Client) {
    let cancelling = client
        .call_until_klipper_has_it("printer.print.cancel")
        .await;

    bench.advance(60.0);
    client.reply_to(cancelling).await.unwrap();
    bench.sees_job(JobState::Cancelled).await;
    bench.write_long_print("long.gcode");
    client
        .run("SDCARD_PRINT_FILE FILENAME=long.gcode")
        .await
        .unwrap();
}

#[tokio::test]
async fn another_print_calls_off_what_a_macro_put_off() {
    let (computer, host) = Computer::build(false);
    let (bench, mut client) = printed_until_the_reboot_is_put_off(host).await;

    cancel_and_print_another(&bench, &mut client).await;
    bench.advance(10.0);
    hears_line(
        &mut client,
        "!! A macro asked to restart this computer. That is not done: another print has begun",
    )
    .await;
    sleep(Duration::from_millis(150)).await;

    assert_eq!(computer.done(), Vec::<String>::new());
}

#[tokio::test]
async fn a_print_begun_since_klipper_last_told_its_status_calls_it_off_too() {
    let (computer, host) = Computer::build(false);
    let (bench, mut client) = printed_until_the_reboot_is_put_off(host).await;

    cancel_and_print_another(&bench, &mut client).await;
    hears_line(
        &mut client,
        "!! A macro asked to restart this computer. That is not done: ",
    )
    .await;

    assert_eq!(computer.done(), Vec::<String>::new());
}

#[tokio::test]
async fn a_stop_calls_off_what_a_macro_put_off() {
    let (computer, host) = Computer::build(false);
    let (bench, mut client) = printed_until_the_reboot_is_put_off(host).await;

    client
        .ask("printer.emergency_stop", json!({}))
        .await
        .unwrap();
    bench.advance(1.0);
    hears_line(
        &mut client,
        "!! A macro asked to restart this computer. That is not done: Klipper is not there to \
         say how the print ended",
    )
    .await;
    sleep(Duration::from_millis(150)).await;

    assert_eq!(computer.done(), Vec::<String>::new());
}

#[tokio::test]
async fn what_waits_for_the_end_of_a_print_is_listed_and_never_done_once_it_is_called_off() {
    let (computer, host) = Computer::build(false);
    let (bench, mut client) = printed_until_the_reboot_is_put_off(host).await;
    let nothing = json!({"waiting": null});
    let waits = json!({"waiting": {"change": "reboot", "filename": "end.gcode"}});

    assert_eq!(client.hears(POWER_CHANGED).await, json!([waits]));
    assert_eq!(client.ask(WAITING, json!({})).await, Ok(waits.clone()));
    assert_eq!(
        bench.get("/tiller/power/waiting").await,
        (200, json!({"result": waits}))
    );
    assert_eq!(client.ask(CALL_OFF, json!({})).await, Ok(json!("ok")));
    assert_eq!(client.hears(POWER_CHANGED).await, json!([nothing]));

    hears_line(
        &mut client,
        "// A macro asked to restart this computer. Somebody called that off.",
    )
    .await;

    assert_eq!(client.ask(WAITING, json!({})).await, Ok(nothing));
    assert_eq!(
        client.ask(CALL_OFF, json!({})).await,
        Err((400, "Nothing waits for the end of a print".to_owned()))
    );

    bench.advance(300.0);
    bench.sees_job(JobState::Complete).await;
    sleep(Duration::from_millis(100)).await;

    assert_eq!(computer.done(), Vec::<String>::new());
}

#[tokio::test]
async fn it_can_still_be_called_off_in_the_rest_after_the_print() {
    let (computer, host) = Computer::build(false);
    let limits = Limits {
        rest_before_power: Duration::from_millis(150),
        ..Limits::default()
    };

    let bench = Bench::start_on(host, Arrival::Ready, limits).await;

    bench.reaches(KlippyState::Ready).await;

    let mut client = print_until_the_reboot_is_put_off(&bench).await;

    bench.advance(300.0);
    bench.sees_job(JobState::Complete).await;

    assert_eq!(client.ask(CALL_OFF, json!({})).await, Ok(json!("ok")));

    sleep(Duration::from_millis(250)).await;

    assert_eq!(computer.done(), Vec::<String>::new());
}

#[tokio::test]
async fn every_app_hears_that_nothing_waits_any_more_once_it_is_carried_out() {
    let (computer, host) = Computer::build(false);
    let (bench, mut client) = printed_until_the_reboot_is_put_off(host).await;

    client.hears(POWER_CHANGED).await;
    bench.advance(300.0);

    assert_eq!(
        client.hears(POWER_CHANGED).await,
        json!([{"waiting": null}])
    );

    computer.does("restart this computer").await;
}

#[tokio::test]
async fn why_a_macro_was_not_obeyed_is_said_and_kept_in_the_console() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;
    let told = "!! A macro asked to restart this computer. That is not done: ";

    client.run(REBOOT_FROM_A_MACRO).await.unwrap();

    let line = client.hears("notify_gcode_response").await[0].clone();
    let kept = client.ask("server.gcode_store", json!({})).await.unwrap();

    assert!(line.as_str().unwrap().starts_with(told), "{line}");
    assert!(
        kept["gcode_store"]
            .as_array()
            .unwrap()
            .iter()
            .any(|kept| kept["message"] == line && kept["type"] == "response")
    );
}
