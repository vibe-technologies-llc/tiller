use std::collections::VecDeque;

use tiller_firmware::FirmwareError;
use tiller_protocol::StatusTree;

use super::*;

fn listening(process: u32) -> Peer {
    Peer {
        process: Some(process),
        user: 1000,
    }
}

struct Klipper {
    link: Link,
    asked: VecDeque<Value>,
}

impl Klipper {
    fn connected(state: &str, status: &Value) -> Self {
        let mut klipper = Self {
            link: Link::new(PathBuf::new()),
            asked: VecDeque::new(),
        };

        klipper.connect(state, status);
        klipper
    }

    fn connect(&mut self, state: &str, status: &Value) {
        self.link.opened(Some(listening(812)));
        self.answer(
            "info",
            &json!({"state": state, "log_file": null, "process_id": 812}),
        );
        self.answer("gcode/subscribe_output", &json!({}));
        self.list_and_subscribe(status);
    }

    fn list_and_subscribe(&mut self, status: &Value) {
        self.answer("list_endpoints", &json!({"endpoints": []}));
        self.answer("objects/list", &json!({"objects": []}));
        self.answer_subscribe(status);
    }

    fn answer_subscribe(&mut self, status: &Value) {
        self.answer(
            "objects/subscribe",
            &json!({"eventtime": 1.0, "status": status}),
        );
    }

    fn answer(&mut self, method: &str, result: &Value) {
        let request = self.next_request().unwrap();

        assert_eq!(request["method"], method);

        self.send(&json!({"id": request["id"], "result": result}));
    }

    fn update(&self, status: &Value) {
        self.send(&json!({
            "update": "status",
            "params": {"eventtime": 2.0, "status": status}
        }));
    }

    fn send(&self, message: &Value) {
        self.link.receive(message.to_string().as_bytes()).unwrap();
    }

    fn next_request(&mut self) -> Option<Value> {
        while let Some(message) = self.link.calls.take_message() {
            self.asked
                .push_back(serde_json::from_slice(&message).unwrap());
        }

        self.asked.pop_front()
    }

    fn enter(&self, objects: Value) -> (u64, Arc<Slot>) {
        let slot = Arc::<Slot>::default();
        let objects = serde_json::from_value(objects).unwrap();

        (self.link.enter(objects, Arc::clone(&slot)), slot)
    }
}

fn unread(slot: &Slot) -> Option<StatusTree> {
    slot.take_unread().map(|update| update.status)
}

fn status(value: Value) -> StatusTree {
    serde_json::from_value(value).unwrap()
}

#[test]
fn klippers_process_is_known_only_when_it_is_the_one_listening() {
    let mut klipper = Klipper::connected("ready", &json!({}));
    let process = |klipper: &Klipper| klipper.link.snapshot.borrow().process();

    assert_eq!(process(&klipper), Some(812));

    klipper.link.closed(&FirmwareError::HungUp.into());
    klipper.asked.clear();

    assert_eq!(process(&klipper), None);

    klipper.link.opened(Some(listening(40)));
    klipper.answer("info", &json!({"state": "ready", "process_id": 812}));

    assert_eq!(process(&klipper), None);
}

#[test]
fn a_field_that_a_restart_took_away_is_null_and_the_rest_comes_whole() {
    let mut klipper = Klipper::connected("ready", &json!({"webhooks": {"state": "ready"}}));

    let (_, probe) = klipper.enter(json!({"probe": null}));

    klipper.answer_subscribe(&json!({
        "webhooks": {"state": "ready"},
        "probe": {"offset": 1.5, "name": "bltouch"}
    }));

    assert_eq!(
        unread(&probe),
        Some(status(json!({"probe": {"offset": 1.5, "name": "bltouch"}})))
    );

    klipper.link.closed(&FirmwareError::HungUp.into());
    klipper.connect("startup", &json!({"webhooks": {"state": "startup"}}));

    assert_eq!(unread(&probe), None);

    klipper.update(&json!({"webhooks": {"state": "ready"}}));

    assert_eq!(klipper.link.snapshot.borrow().state, KlippyState::Startup);

    klipper.list_and_subscribe(&json!({
        "webhooks": {"state": "ready"},
        "probe": {"offset": 1.5}
    }));

    assert_eq!(klipper.link.snapshot.borrow().state, KlippyState::Ready);
    assert_eq!(
        unread(&probe),
        Some(status(json!({"probe": {"offset": 1.5, "name": null}})))
    );
}

#[test]
fn whoever_wants_what_is_just_being_dropped_waits_until_it_is_held_again() {
    let mut klipper = Klipper::connected("ready", &json!({"webhooks": {"state": "ready"}}));

    let (first, _) = klipper.enter(json!({"fan": null}));

    klipper.answer_subscribe(&json!({"webhooks": {"state": "ready"}, "fan": {"speed": 0.5}}));
    klipper.link.leave(first);

    let (_, second) = klipper.enter(json!({"fan": ["speed"]}));

    klipper.answer_subscribe(&json!({"webhooks": {"state": "ready"}}));

    assert_eq!(unread(&second), None);

    klipper.answer_subscribe(&json!({"webhooks": {"state": "ready"}, "fan": {"speed": 0.7}}));

    assert_eq!(
        unread(&second),
        Some(status(json!({"fan": {"speed": 0.7}})))
    );
    assert_eq!(klipper.next_request(), None);
}

#[test]
fn becoming_ready_while_a_subscription_is_on_its_way_is_seen_in_its_reply() {
    let mut klipper = Klipper::connected("startup", &json!({"webhooks": {"state": "startup"}}));

    let (_, config) = klipper.enter(json!({"configfile": ["settings"]}));

    klipper.update(&json!({"webhooks": {"state": "ready"}}));
    klipper.answer_subscribe(&json!({
        "webhooks": {"state": "ready"},
        "configfile": {"settings": {}}
    }));

    assert_eq!(klipper.link.snapshot.borrow().state, KlippyState::Startup);
    assert_eq!(unread(&config), None);

    klipper.list_and_subscribe(&json!({
        "webhooks": {"state": "ready"},
        "configfile": {"settings": {}}
    }));

    assert_eq!(klipper.link.snapshot.borrow().state, KlippyState::Ready);
    assert_eq!(
        unread(&config),
        Some(status(json!({"configfile": {"settings": {}}})))
    );
    assert_eq!(klipper.next_request(), None);
}

#[test]
fn what_klipper_said_last_is_there_until_it_speaks_again_however_often_nobody_answers() {
    let printing = json!({"webhooks": {"state": "ready"}, "print_stats": {"state": "printing"}});
    let mut klipper = Klipper::connected("ready", &printing);
    let before = |klipper: &Klipper| klipper.link.snapshot.borrow().before_the_link_went.clone();

    klipper.link.closed(&FirmwareError::HungUp.into());

    let left = before(&klipper).unwrap();

    klipper.link.closed(&FirmwareError::HungUp.into());

    assert_eq!(left.status, status(printing.clone()));
    assert_eq!(left.process(), Some(812));
    assert!(Arc::ptr_eq(&left, &before(&klipper).unwrap()));

    klipper.connect("ready", &printing);
    klipper.link.closed(&FirmwareError::HungUp.into());

    let left_later = before(&klipper).unwrap();

    assert!(!Arc::ptr_eq(&left, &left_later));
    assert_eq!(left_later.before_the_link_went, None);
}

#[test]
fn a_subscriber_that_waits_is_let_go_when_klipper_hangs_up() {
    let klipper = Klipper::connected("ready", &json!({"webhooks": {"state": "ready"}}));
    let (_, fan) = klipper.enter(json!({"fan": null}));

    assert_eq!(unread(&fan), None);

    klipper.link.closed(&FirmwareError::HungUp.into());

    assert_eq!(unread(&fan), Some(StatusTree::default()));
}
