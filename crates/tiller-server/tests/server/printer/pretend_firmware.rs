use std::{
    collections::{BTreeMap, HashMap},
    fmt::{self, Debug, Formatter},
    future::ready,
    path::PathBuf,
    pin::Pin,
    sync::Arc,
};

use parking_lot::Mutex;
use serde_json::{Value, json};
use tiller_firmware::{
    Answer, Arguments, Events, Firmware, FirmwareError, FirmwareEvent, RemoteMethod, Request, Slot,
    Snapshot, Subscription,
};
use tiller_protocol::{
    KlippyState, StatusTree,
    calls::printer::{ObjectSelection, ObjectStatus, PrinterInfo},
    objects::{WEBHOOKS, Webhooks},
};
use tokio::sync::{broadcast, mpsc, oneshot, watch};

pub const SHUTDOWN: &str = "Somebody pressed stop";
pub const NOBODY_ELSE_FOLLOWS: &str = "beeper";
pub const HEAT_UP: &str = "M109 S215";

const MESSAGES_KEPT: usize = 64;

type Reply = Result<Value, FirmwareError>;
pub type Release = oneshot::Sender<()>;

struct Follower {
    objects: ObjectSelection,
    slot: Arc<Slot>,
}

#[derive(Default)]
struct Doings {
    scripts: Vec<String>,
    heating: Vec<oneshot::Sender<Reply>>,
    followers: BTreeMap<u64, Follower>,
    last_follower: u64,
    methods: HashMap<String, broadcast::Sender<Arguments>>,
    held_subscriptions: Option<mpsc::UnboundedSender<Release>>,
}

struct Inside {
    gcodes: PathBuf,
    snapshot: watch::Sender<Snapshot>,
    events: broadcast::Sender<FirmwareEvent>,
    doings: Mutex<Doings>,
}

#[derive(Clone)]
pub struct PretendFirmware(Arc<Inside>);

impl Debug for PretendFirmware {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("PretendFirmware")
    }
}

impl PretendFirmware {
    pub fn ready_to_print_from(gcodes: PathBuf) -> Self {
        let status = tree(json!({
            "webhooks": {"state": "ready", "state_message": "Printer is ready"},
            "print_stats": {
                "filename": "", "state": "standby", "message": "",
                "total_duration": 0.0, "print_duration": 0.0, "filament_used": 0.0
            },
            "virtual_sdcard": {"file_path": null, "progress": 0.0, "is_active": false},
            "pause_resume": {"is_paused": false},
            "extruder": {"temperature": 21.0, "target": 0.0},
            NOBODY_ELSE_FOLLOWS: {"tone": 440}
        }));

        let info: PrinterInfo =
            serde_json::from_value(json!({"state": "ready", "software_version": "pretend-1"}))
                .unwrap();

        Self(Arc::new(Inside {
            gcodes,
            snapshot: watch::Sender::new(Snapshot {
                state: KlippyState::Ready,
                reason: "Printer is ready".to_owned(),
                info: Some(info),
                objects: status.names().map(str::to_owned).collect(),
                status,
                ..Snapshot::default()
            }),
            events: broadcast::Sender::new(MESSAGES_KEPT),
            doings: Mutex::default(),
        }))
    }

    pub fn scripts(&self) -> Vec<String> {
        self.0.doings.lock().scripts.clone()
    }

    pub fn is_followed(&self, object: &str) -> bool {
        self.0
            .doings
            .lock()
            .followers
            .values()
            .any(|follower| follower.objects.contains_key(object))
    }

    pub fn holds_subscriptions(&self) -> mpsc::UnboundedReceiver<Release> {
        let (held, holding) = mpsc::unbounded_channel();

        self.0.doings.lock().held_subscriptions = Some(held);
        holding
    }

    pub fn loses_klipper(&self) {
        self.0
            .snapshot
            .send_modify(|snapshot| snapshot.state = KlippyState::Disconnected);
    }

    pub fn finds_klipper_again(&self) {
        self.change(json!({}));
    }

    pub fn prints_for(&self, seconds: f64) {
        self.0
            .snapshot
            .send_modify(|snapshot| snapshot.eventtime += seconds);
        self.change(json!({
            "print_stats": {"total_duration": seconds, "print_duration": seconds}
        }));
    }

    pub fn finishes(&self) {
        self.ends_as("complete");
    }

    pub fn a_macro_calls(&self, method: &str, arguments: &Value) {
        let arguments = arguments.as_object().unwrap().clone();

        self.0.doings.lock().methods[method]
            .send(arguments)
            .unwrap();
    }

    pub fn change(&self, delta: Value) {
        let delta = tree(delta);

        self.0.snapshot.send_modify(|snapshot| {
            snapshot.status.merge(delta.clone());

            let webhooks = snapshot.status.read::<Webhooks>(WEBHOOKS).unwrap();

            snapshot.state = webhooks.state;
            snapshot.reason = webhooks.state_message;

            for follower in self.0.doings.lock().followers.values() {
                let status = picked(&follower.objects, &delta);

                if !status.is_empty() {
                    follower.slot.put(ObjectStatus {
                        eventtime: snapshot.eventtime,
                        status,
                    });
                }
            }
        });
    }

    fn ends_as(&self, state: &str) {
        self.change(json!({
            "print_stats": {"state": state},
            "virtual_sdcard": {"is_active": false},
            "pause_resume": {"is_paused": false}
        }));
    }

    fn says(&self, line: &str) {
        let line = line.to_owned();

        let _ = self.0.events.send(FirmwareEvent::Output { line });
    }

    fn state_of_the_print(&self) -> String {
        self.0.snapshot.borrow().status.raw("print_stats").unwrap()["state"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    fn refuse_after_a_stop(&self) -> Result<(), FirmwareError> {
        match self.0.snapshot.borrow().state {
            KlippyState::Ready => Ok(()),
            _ => Err(refused(SHUTDOWN)),
        }
    }

    fn run(&self, script: &str) -> Reply {
        self.refuse_after_a_stop()?;

        let Some(name) = script.strip_prefix("SDCARD_PRINT_FILE FILENAME=") else {
            self.says(&format!("echo: {script}"));
            return Ok(json!({}));
        };
        let name = name.trim_matches('"');
        let path = self.0.gcodes.join(name);

        if !path.is_file() {
            return Err(refused("Unable to open file"));
        }

        self.change(json!({
            "print_stats": {"filename": name, "state": "printing", "total_duration": 0.0},
            "virtual_sdcard": {"file_path": path, "is_active": true}
        }));

        Ok(json!({}))
    }

    fn steer(&self, from: &str, change: impl FnOnce(&Self)) -> Reply {
        self.refuse_after_a_stop()?;

        if self.state_of_the_print() != from {
            return Err(refused(&format!("The print is not {from}")));
        }

        change(self);
        Ok(json!({}))
    }

    fn shuts_down(&self) {
        self.change(json!({
            "webhooks": {"state": "shutdown", "state_message": SHUTDOWN},
            "virtual_sdcard": {"is_active": false}
        }));

        for heating in self.0.doings.lock().heating.drain(..) {
            let _ = heating.send(Err(refused(SHUTDOWN)));
        }

        let _ = self.0.events.send(FirmwareEvent::State {
            state: KlippyState::Shutdown,
            reason: SHUTDOWN.to_owned(),
        });
    }
}

impl Firmware for PretendFirmware {
    fn snapshot(&self) -> watch::Ref<'_, Snapshot> {
        self.0.snapshot.borrow()
    }

    fn watch(&self) -> watch::Receiver<Snapshot> {
        self.0.snapshot.subscribe()
    }

    fn ask(&self, request: Request<'_>) -> Answer<Value> {
        let reply = match request {
            Request::Info => Ok(json!(self.0.snapshot.borrow().info)),
            Request::ListObjects => Ok(json!({"objects": self.0.snapshot.borrow().objects})),
            Request::GcodeHelp => Ok(json!({"SDCARD_PRINT_FILE": "Print a file"})),
            Request::QueryEndstops => Ok(json!({"x": "open"})),

            Request::RunScript(HEAT_UP) => {
                let (heated, is_heated) = oneshot::channel();

                self.0.doings.lock().heating.push(heated);

                return Box::pin(async { is_heated.await.unwrap() });
            }

            Request::RunScript(script) => {
                self.0.doings.lock().scripts.push(script.to_owned());
                self.run(script)
            }

            Request::Pause => self.steer("printing", |firmware| {
                firmware.change(json!({
                    "print_stats": {"state": "paused"},
                    "virtual_sdcard": {"is_active": false},
                    "pause_resume": {"is_paused": true}
                }));
            }),

            Request::Resume => self.steer("paused", |firmware| {
                firmware.change(json!({
                    "print_stats": {"state": "printing"},
                    "virtual_sdcard": {"is_active": true},
                    "pause_resume": {"is_paused": false}
                }));
            }),

            Request::Cancel => self.steer("printing", |firmware| firmware.ends_as("cancelled")),
        };

        Box::pin(ready(reply))
    }

    fn query(&self, objects: ObjectSelection) -> Answer<ObjectStatus> {
        let snapshot = self.0.snapshot.borrow();

        Box::pin(ready(Ok(ObjectStatus {
            eventtime: snapshot.eventtime,
            status: picked(&objects, &snapshot.status),
        })))
    }

    fn emergency_stop(&self) -> Answer<Value> {
        self.shuts_down();
        Box::pin(ready(Ok(json!({}))))
    }

    fn follow(&self, objects: ObjectSelection) -> Subscription {
        let slot = Arc::<Slot>::default();
        let snapshot = self.0.snapshot.borrow();
        let mut doings = self.0.doings.lock();

        slot.put(ObjectStatus {
            eventtime: snapshot.eventtime,
            status: picked(&objects, &snapshot.status),
        });
        doings.last_follower += 1;

        let id = doings.last_follower;
        let follower = Follower {
            objects,
            slot: Arc::clone(&slot),
        };

        doings.followers.insert(id, follower);

        Subscription::new(
            slot,
            Undoing::of(self, move |doings| {
                doings.followers.remove(&id);
            }),
        )
    }

    fn subscribe(
        &self,
        objects: ObjectSelection,
    ) -> Pin<Box<dyn Future<Output = Subscription> + Send>> {
        let subscription = self.follow(objects);
        let held = self.0.doings.lock().held_subscriptions.clone();

        Box::pin(async move {
            if let Some(held) = held {
                let (release, released) = oneshot::channel();

                held.send(release).unwrap();
                released.await.unwrap();
            }

            subscription.begun().await
        })
    }

    fn events(&self) -> Events {
        Events::new(self.0.events.subscribe(), self.clone())
    }

    fn register_remote_method(&self, name: &str) -> Result<RemoteMethod, FirmwareError> {
        let mut doings = self.0.doings.lock();

        if doings.methods.contains_key(name) {
            return Err(FirmwareError::RemoteMethodTaken {
                name: name.to_owned(),
            });
        }

        let (sender, calls) = broadcast::channel(MESSAGES_KEPT);
        let given_back = name.to_owned();

        doings.methods.insert(name.to_owned(), sender);

        Ok(RemoteMethod::new(
            name.to_owned(),
            calls,
            Undoing::of(self, move |doings| {
                doings.methods.remove(&given_back);
            }),
        ))
    }
}

struct Undoing {
    firmware: PretendFirmware,
    undo: Box<dyn Fn(&mut Doings) + Send + Sync>,
}

impl Undoing {
    fn of(firmware: &PretendFirmware, undo: impl Fn(&mut Doings) + Send + Sync + 'static) -> Self {
        Self {
            firmware: firmware.clone(),
            undo: Box::new(undo),
        }
    }
}

impl Drop for Undoing {
    fn drop(&mut self) {
        (self.undo)(&mut self.firmware.0.doings.lock());
    }
}

fn tree(status: Value) -> StatusTree {
    serde_json::from_value(status).unwrap()
}

fn refused(message: &str) -> FirmwareError {
    FirmwareError::Refused {
        message: message.to_owned(),
    }
}

fn picked(objects: &ObjectSelection, status: &StatusTree) -> StatusTree {
    objects
        .iter()
        .filter_map(|(object, wanted)| {
            let mut fields = status.raw(object)?.as_object()?.clone();

            if let Some(wanted) = wanted {
                fields.retain(|field, _| wanted.contains(field));
            }

            (!fields.is_empty()).then(|| (object.clone(), Value::Object(fields)))
        })
        .collect()
}
