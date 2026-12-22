use std::{
    collections::HashMap,
    convert::Infallible,
    fs,
    future::pending,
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
    time::sleep,
};

use crate::bench::Bench;

const RESTART: &str = "machine.services.restart";
const STOP: &str = "machine.services.stop";
const START: &str = "machine.services.start";
const DONE: &str = "ok";

const UNITS: [&str; 4] = ["crowsnest", "klipper", "ssh", "tillerd@pi"];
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

struct PretendManager {
    done: Arc<Mutex<Vec<String>>>,
    changes: Mutex<Option<UnboundedReceiver<Unit>>>,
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
                .map(|name| unit(name, "active", "running"))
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

    fn act<'a>(&'a self, action: ServiceAction, service: &'a Service) -> Answer<'a, ()> {
        Box::pin(async move {
            if self.refuses {
                return Err(MachineError::NotPermitted {
                    deed: Deed::Service(action, service.clone()),
                });
            }

            self.done.lock().push(format!("{action} {}", service.name));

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

struct Computer {
    root: TempDir,
    done: Arc<Mutex<Vec<String>>>,
    samples: Arc<AtomicUsize>,
    changes: UnboundedSender<Unit>,
}

impl Computer {
    fn build(refuses: bool) -> (Self, Host) {
        let root = tempfile::tempdir().unwrap();
        let (changes, incoming) = unbounded_channel();
        let kernel = CountingKernel::default();
        let done = Arc::default();

        let computer = Self {
            root,
            done: Arc::clone(&done),
            samples: kernel.samples.clone(),
            changes,
        };

        computer.write("proc/self/cgroup", "0::/system.slice/tillerd@pi.service\n");
        computer.write(
            &format!("proc/{}/cgroup", process::id()),
            "0::/system.slice/klipper.service\n",
        );
        computer.throttle("0");

        let manager = PretendManager {
            done,
            changes: Mutex::new(Some(incoming)),
            refuses,
        };
        let start = Moment {
            unix: 0.0,
            since_start: Duration::ZERO,
        };

        let machine = Machine::new(computer.root.path(), kernel, manager, Vec::new(), start);

        (computer, Host::new(machine))
    }

    fn write(&self, path: &str, text: &str) {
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

    fn done(&self) -> Vec<String> {
        self.done.lock().clone()
    }
}

async fn bench_on(host: Host) -> Bench {
    let limits = Limits {
        sample_every: Duration::from_millis(10),
        ..Limits::default()
    };
    let bench = Bench::start_on(host, Arrival::Ready, limits).await;

    bench.reaches(KlippyState::Ready).await;
    bench
}

fn of(service: &str) -> Value {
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
        json!(["crowsnest", "klipper", "tillerd@pi"])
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
    let samples = || computer.samples.load(Ordering::Relaxed);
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
