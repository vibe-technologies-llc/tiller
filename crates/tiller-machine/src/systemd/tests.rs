use std::{os::unix::net::UnixStream, sync::Arc};

use parking_lot::Mutex as Lock;
use tokio::{sync::mpsc, time::timeout};
use zbus::{Guid, interface};

use super::*;
use crate::ServiceKind;

const KLIPPERS_UNIT: &str = "/org/freedesktop/systemd1/unit/klipper_2eservice";
const NEVER_STARTED: &str = "/org/freedesktop/systemd1/unit/klipper_2d2_2eservice";
const PATIENCE: Duration = Duration::from_secs(10);

type Calls = Arc<Lock<Vec<String>>>;

#[derive(Clone, Copy)]
enum Mood {
    Obliging,
    RefusedByPolkit,
    Masked,
}

struct PretendManager {
    calls: Calls,
    mood: Mood,
}

struct PretendLogin {
    calls: Calls,
    mood: Mood,
}

struct PretendUnit {
    invocation: Vec<u8>,
}

fn listed(name: &str, load_state: &str) -> ListedUnit {
    let nowhere = || OwnedObjectPath::try_from("/").unwrap();

    (
        name.to_owned(),
        String::new(),
        load_state.to_owned(),
        "active".to_owned(),
        "running".to_owned(),
        String::new(),
        nowhere(),
        0,
        String::new(),
        nowhere(),
    )
}

fn pattern_asked_for() -> (Vec<String>, Vec<String>) {
    (vec![LOADED.to_owned()], vec!["klipper*.service".to_owned()])
}

impl PretendManager {
    fn job(&self, verb: &str, name: &str, mode: &str) -> fdo::Result<OwnedObjectPath> {
        self.calls.lock().push(format!("{verb} {name} {mode}"));

        match self.mood {
            Mood::Obliging => Ok(OwnedObjectPath::try_from("/job/1").unwrap()),
            Mood::RefusedByPolkit => Err(fdo::Error::InteractiveAuthorizationRequired(
                "Interactive authentication required.".to_owned(),
            )),
            Mood::Masked => Err(fdo::Error::Failed("Unit is masked.".to_owned())),
        }
    }
}

#[allow(clippy::needless_pass_by_value, clippy::unused_self)]
#[interface(name = "org.freedesktop.systemd1.Manager")]
impl PretendManager {
    fn subscribe(&self) {
        self.calls.lock().push("subscribe".to_owned());
    }

    fn list_units_by_names(&self, names: Vec<String>) -> Vec<ListedUnit> {
        names
            .iter()
            .map(|name| {
                let is_there = ["klipper.service", "tillerd@pi.service"].contains(&&**name);

                listed(name, if is_there { LOADED } else { "not-found" })
            })
            .collect()
    }

    fn list_units_by_patterns(
        &self,
        states: Vec<String>,
        patterns: Vec<String>,
    ) -> Vec<ListedUnit> {
        assert_eq!((states, patterns), pattern_asked_for());

        ["klipper-2.service", "klipper.service", "klipperish.service"]
            .map(|name| listed(name, LOADED))
            .to_vec()
    }

    fn load_unit(&self, name: &str) -> OwnedObjectPath {
        OwnedObjectPath::try_from(match name {
            "klipper.service" => KLIPPERS_UNIT,
            _ => NEVER_STARTED,
        })
        .unwrap()
    }

    fn start_unit(&self, name: &str, mode: &str) -> fdo::Result<OwnedObjectPath> {
        self.job("start", name, mode)
    }

    fn stop_unit(&self, name: &str, mode: &str) -> fdo::Result<OwnedObjectPath> {
        self.job("stop", name, mode)
    }

    fn restart_unit(&self, name: &str, mode: &str) -> fdo::Result<OwnedObjectPath> {
        self.job("restart", name, mode)
    }

    #[zbus(property)]
    fn virtualization(&self) -> String {
        "kvm".to_owned()
    }
}

#[interface(name = "org.freedesktop.systemd1.Unit")]
impl PretendUnit {
    #[zbus(property, name = "InvocationID")]
    fn invocation_id(&self) -> Vec<u8> {
        self.invocation.clone()
    }
}

impl PretendLogin {
    fn switch(&self, verb: &str, interactive: bool) -> fdo::Result<()> {
        self.calls.lock().push(format!("{verb} {interactive}"));

        match self.mood {
            Mood::Obliging => Ok(()),
            _ => Err(fdo::Error::AccessDenied("Permission denied".to_owned())),
        }
    }
}

#[allow(clippy::unused_self)]
#[interface(name = "org.freedesktop.login1.Manager")]
impl PretendLogin {
    fn power_off(&self, interactive: bool) -> fdo::Result<()> {
        self.switch("power off", interactive)
    }

    fn reboot(&self, interactive: bool) -> fdo::Result<()> {
        self.switch("reboot", interactive)
    }

    fn can_power_off(&self) -> &'static str {
        "yes"
    }

    fn can_reboot(&self) -> &'static str {
        match self.mood {
            Mood::Obliging => "yes",
            _ => "challenge",
        }
    }
}

async fn pretend(mood: Mood) -> (Systemd, Connection, Calls) {
    let calls = Calls::default();
    let (ours, theirs) = UnixStream::pair().unwrap();

    let serving = Builder::unix_stream(theirs)
        .server(Guid::generate())
        .p2p()
        .serve_at(
            "/org/freedesktop/systemd1",
            PretendManager {
                calls: calls.clone(),
                mood,
            },
        )
        .serve_at(
            KLIPPERS_UNIT,
            PretendUnit {
                invocation: vec![0xbd, 0xa7, 0x05],
            },
        )
        .serve_at(
            NEVER_STARTED,
            PretendUnit {
                invocation: vec![0; 16],
            },
        )
        .serve_at(
            "/org/freedesktop/login1",
            PretendLogin {
                calls: calls.clone(),
                mood,
            },
        )
        .build();
    let asking = Builder::unix_stream(ours).p2p().build();

    let (serving, asking) = tokio::try_join!(serving, asking).unwrap();

    (Systemd::over(asking), serving, calls)
}

fn allowed() -> AllowedServices {
    AllowedServices::new(Some("tillerd@pi".to_owned()), Vec::new())
}

fn service(name: &str, kind: ServiceKind) -> Service {
    Service {
        name: name.to_owned(),
        kind,
    }
}

#[tokio::test]
async fn only_units_that_exist_and_are_allowed_are_listed_and_each_once() {
    let (systemd, _serving, _) = pretend(Mood::Obliging).await;

    let units = systemd.loaded(&allowed()).await.unwrap();
    let names = units.iter().map(|unit| &*unit.name).collect::<Vec<_>>();

    assert_eq!(names, ["klipper", "klipper-2", "tillerd@pi"]);
    assert_eq!(units[0].state.active_state, "active");
    assert_eq!(units[0].state.sub_state, "running");
    assert_eq!(systemd.virtualization().await.unwrap(), "kvm");
}

#[tokio::test]
async fn an_action_reaches_the_unit_it_names() {
    let (systemd, _serving, calls) = pretend(Mood::Obliging).await;
    let klipper = service("klipper", ServiceKind::Klipper);

    for action in [
        ServiceAction::Start,
        ServiceAction::Stop,
        ServiceAction::Restart,
    ] {
        systemd.act(action, &klipper).await.unwrap();
    }

    systemd.power(PowerAction::ShutDown).await.unwrap();
    systemd.power(PowerAction::Reboot).await.unwrap();

    assert_eq!(
        *calls.lock(),
        [
            "start klipper.service replace",
            "stop klipper.service replace",
            "restart klipper.service replace",
            "power off false",
            "reboot false",
        ]
    );
    assert!(systemd.may_power().await.unwrap());
}

#[tokio::test]
async fn a_run_is_known_by_what_systemd_calls_it() {
    let (systemd, _serving, _) = pretend(Mood::Obliging).await;
    let run = async |name| {
        systemd
            .last_run(&service(name, ServiceKind::Klipper))
            .await
            .unwrap()
    };

    assert_eq!(run("klipper").await, "bda705");
    assert_eq!(run("klipper-2").await, "");
}

#[tokio::test]
async fn a_refusal_by_polkit_says_what_is_missing() {
    let (systemd, _serving, _) = pretend(Mood::RefusedByPolkit).await;
    let klipper = service("klipper", ServiceKind::Klipper);
    let screen = service("KlipperScreen", ServiceKind::Named);

    let of_klipper = systemd.act(ServiceAction::Stop, &klipper).await;
    let of_screen = systemd.act(ServiceAction::Start, &screen).await;
    let of_power = systemd.power(PowerAction::Reboot).await;
    let words = |refused: Result<(), MachineError>| refused.unwrap_err().to_string();

    assert_eq!(
        words(of_klipper),
        "polkit does not let tillerd stop klipper: its rule, \
         /usr/share/polkit-1/rules.d/tillerd.rules, is missing, or tillerd was not started as the \
         service tillerd@<user>"
    );
    assert!(words(of_screen).contains("/etc/tiller/tiller.toml"));
    assert!(words(of_power).starts_with("polkit does not let tillerd restart this computer: "));
    assert!(!systemd.may_power().await.unwrap());
}

#[tokio::test]
async fn any_other_refusal_keeps_the_words_of_systemd() {
    let (systemd, _serving, _) = pretend(Mood::Masked).await;
    let klipper = service("klipper", ServiceKind::Klipper);

    let refused = systemd.act(ServiceAction::Start, &klipper).await;

    assert_eq!(
        refused.unwrap_err().to_string(),
        "systemd did not start klipper: Unit is masked."
    );
}

async fn change(serving: &Connection, unit: &str, active_state: &str, sub_state: &str) {
    let path = format!("{UNITS}/{unit}");
    let changed = HashMap::from([
        ("ActiveState", zbus::Variant::from(active_state)),
        ("SubState", zbus::Variant::from(sub_state)),
    ]);

    serving
        .emit_signal(
            None::<&str>,
            &*path,
            "org.freedesktop.DBus.Properties",
            "PropertiesChanged",
            &(UNIT, changed, Vec::<&str>::new()),
        )
        .await
        .unwrap();
}

#[tokio::test]
async fn a_change_of_an_allowed_unit_is_told_and_the_lost_bus_ends_it() {
    let (systemd, serving, _) = pretend(Mood::Obliging).await;
    let (tell, mut told) = mpsc::unbounded_channel();

    let following = tokio::spawn(async move {
        systemd
            .follow(&allowed(), &move |unit: Unit| tell.send(unit).unwrap())
            .await
    });
    let mut next = async || {
        let unit = timeout(PATIENCE, told.recv()).await.unwrap().unwrap();

        (unit.name, unit.state.active_state, unit.state.sub_state)
    };
    let state =
        |name: &str, active: &str, sub: &str| (name.to_owned(), active.to_owned(), sub.to_owned());

    for name in ["klipper", "klipper-2", "tillerd@pi"] {
        assert_eq!(next().await, state(name, "active", "running"));
    }

    change(&serving, "ssh_2eservice", "inactive", "dead").await;
    change(&serving, "klipper_2eservice", "active", "running").await;
    change(&serving, "klipper_2d2_2eservice", "deactivating", "stop").await;
    change(&serving, "tillerd_40pi_2eservice", "failed", "failed").await;

    assert_eq!(next().await, state("klipper-2", "deactivating", "stop"));
    assert_eq!(next().await, state("tillerd@pi", "failed", "failed"));

    serving.close().await.unwrap();

    let ended = timeout(PATIENCE, following).await.unwrap().unwrap();

    assert!(ended.is_err());
}

#[test]
fn a_label_that_is_no_name_is_not_read() {
    assert_eq!(unescaped("klipper_2dmcu").as_deref(), Some("klipper-mcu"));
    assert_eq!(unescaped("klipper_2"), None);
    assert_eq!(unescaped("klipper_zz"), None);
    assert_eq!(unescaped("klipper_ff"), None);
}
