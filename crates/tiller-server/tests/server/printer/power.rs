use std::{collections::BTreeMap, future::pending, io, path::Path, sync::Arc, time::Duration};

use serde_json::{Map, Value, json};
use tiller_config::{Config, PowerSection};
use tiller_machine::{Kernel, Machine, Moment, NoServiceManager, OutputLine};
use tiller_protocol::{KlippyState, objects::JobState};
use tiller_server::{App, Host, Limits, Registry, WayOut, serve};
use tiller_sim::Arrival;
use tokio::{
    net::TcpListener,
    time::{sleep, timeout},
};
use tokio_rustls::rustls::RootCertStore;

use crate::printer::{
    bench::{Bench, Client, PATIENCE},
    host::{Computer, hears_line},
    relay::{Generation, PASSWORD, Relay},
};

const DEVICES: &str = "machine.device_power.devices";
const GET: &str = "machine.device_power.get_device";
const SWITCH: &str = "machine.device_power.post_device";
const START: &str = "printer.print.start";
const CHANGED: &str = "notify_power_changed";
const LONG_ENOUGH_TO_SEE_NOTHING: Duration = Duration::from_millis(60);

fn section(fields: Value) -> PowerSection {
    serde_json::from_value(fields).unwrap()
}

fn with(mut fields: Value, more: &Value) -> Value {
    fields
        .as_object_mut()
        .unwrap()
        .extend(more.as_object().unwrap().clone());

    fields
}

fn plain(relay: &Relay) -> Value {
    let address = relay.address;

    json!({
        "type": "http",
        "on_url": format!("http://{address}/plain/on"),
        "off_url": format!("http://{address}/plain/off"),
        "status_url": format!("http://{address}/plain/state"),
    })
}

fn for_prints(fields: Value) -> Value {
    with(
        fields,
        &json!({"on_when_job_queued": true, "locked_while_printing": true}),
    )
}

fn reaching_only_this_computer(host: Host) -> Host {
    host.with_way_out(WayOut::Only {
        address: "127.0.0.1:1".parse().unwrap(),
        authorities: Arc::new(RootCertStore::empty()),
    })
}

fn quick() -> Limits {
    Limits {
        rest_before_power: Duration::from_millis(50),
        rest_after_power_on: Duration::from_millis(50),
        power_answer: Duration::from_millis(500),
        power_followed_every: Duration::from_millis(20),
        power_asked_again_after: Duration::from_millis(50),
        klipper_met_within: Duration::from_millis(500),
        ..Limits::default()
    }
}

struct House {
    bench: Bench,
    client: Client,
}

impl House {
    async fn with<const COUNT: usize>(devices: [(&str, Value); COUNT]) -> Self {
        let host = Host::new(Machine::absent());

        Self::on(host, devices, |_| {}, Arrival::Ready, quick()).await
    }

    async fn on<const COUNT: usize>(
        host: Host,
        devices: [(&str, Value); COUNT],
        configure: impl FnOnce(&mut Config),
        arrival: Arrival,
        limits: Limits,
    ) -> Self {
        let power = devices
            .into_iter()
            .map(|(name, fields)| (name.to_owned(), section(fields)))
            .collect::<BTreeMap<_, _>>();
        let state = match arrival {
            Arrival::Ready => KlippyState::Ready,
            Arrival::Starting => KlippyState::Startup,
            Arrival::Failed(_) => KlippyState::Error,
        };

        let bench = Bench::start_in(
            tempfile::tempdir().unwrap(),
            reaching_only_this_computer(host),
            |config| {
                config.power = power;
                configure(config);
            },
            arrival,
            limits,
        )
        .await;

        bench.reaches(state).await;

        let client = bench.connect().await;

        Self { bench, client }
    }

    async fn is_told(&mut self, device: &str, state: &str) {
        let told = timeout(PATIENCE, async {
            loop {
                let list = self.client.ask(DEVICES, json!({})).await.unwrap();
                let is_so = list["devices"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|told| told["device"] == device && told["status"] == state);

                if is_so {
                    return;
                }

                sleep(Duration::from_millis(5)).await;
            }
        });

        assert!(told.await.is_ok(), "{device} is never told as {state}");
    }

    async fn switch(&mut self, device: &str, action: &str) -> Result<Value, (i64, String)> {
        self.client
            .ask(SWITCH, json!({"device": device, "action": action}))
            .await
    }

    async fn print(&mut self) -> Result<Value, (i64, String)> {
        self.bench.write_long_print("long.gcode");
        self.client
            .ask(START, json!({"filename": "long.gcode"}))
            .await
    }

    async fn is_printing(&self) {
        self.bench.advance(5.0);
        self.bench.sees_job(JobState::Printing).await;
    }

    fn a_macro_asks(&self, device: &str, state: &Value) {
        let params = Map::from_iter([
            ("device".to_owned(), json!(device)),
            ("state".to_owned(), state.clone()),
        ]);

        self.bench
            .simulator
            .call_remote_method("set_device_power", &params)
            .unwrap();
    }

    fn has_printed(&self) -> bool {
        self.bench
            .simulator
            .scripts()
            .iter()
            .any(|script| script.starts_with("SDCARD_PRINT_FILE"))
    }
}

async fn follows_a_print(relay: &Relay, fields: Value) {
    let mut house = House::with([("printer", for_prints(fields))]).await;

    house.is_told("printer", "off").await;
    house.print().await.unwrap();

    assert!(relay.is_on());

    house.is_printing().await;

    let refused = house.switch("printer", "off").await;

    assert_eq!(
        refused,
        Err((
            400,
            "Refused during a print: long.gcode is printing".to_owned()
        ))
    );

    house.a_macro_asks("printer", &json!("off"));
    hears_line(
        &mut house.client,
        "// A macro asked to switch printer off. That is done once the print of long.gcode has \
         ended.",
    )
    .await;

    let waiting = house
        .client
        .ask("tiller.power.waiting", json!({}))
        .await
        .unwrap();

    assert_eq!(
        waiting,
        json!({
            "waiting": null,
            "devices": [{"device": "printer", "filename": "long.gcode"}]
        })
    );
    assert!(relay.is_on());

    house.bench.advance(300.0);
    house.bench.sees_job(JobState::Complete).await;
    relay.becomes(false).await;
    house.is_told("printer", "off").await;
}

#[tokio::test]
async fn a_plain_relay_is_on_before_a_print_locked_during_it_and_off_after_it() {
    let relay = Relay::start(false).await;

    follows_a_print(&relay, plain(&relay)).await;
}

#[tokio::test]
async fn a_tasmota_follows_a_print() {
    let relay = Relay::start(false).await;

    follows_a_print(
        &relay,
        json!({
            "type": "tasmota",
            "address": relay.address.to_string(),
            "password": PASSWORD
        }),
    )
    .await;
}

#[tokio::test]
async fn both_generations_of_a_shelly_follow_a_print() {
    for generation in [Generation::First, Generation::Second] {
        let relay = Relay::start(false).await.of_generation(generation);

        follows_a_print(
            &relay,
            json!({
                "type": "shelly",
                "address": relay.address.to_string(),
                "password": PASSWORD
            }),
        )
        .await;
    }
}

#[tokio::test]
async fn a_switch_of_home_assistant_follows_a_print() {
    let relay = Relay::start(false).await;

    follows_a_print(
        &relay,
        json!({
            "type": "homeassistant",
            "address": relay.address.ip().to_string(),
            "port": relay.address.port(),
            "token": PASSWORD,
            "device": "switch.printer",
            "status_delay": 0.001
        }),
    )
    .await;
}

#[tokio::test]
async fn a_pin_of_klippers_follows_a_print() {
    let fields = for_prints(json!({"type": "klipper_device", "object_name": "output_pin supply"}));
    let mut house = House::with([("printer", fields)]).await;
    let value = |house: &House| {
        house
            .bench
            .simulator
            .status()
            .raw("output_pin supply")
            .unwrap()["value"]
            .as_f64()
    };

    house.is_told("printer", "off").await;
    house.print().await.unwrap();

    assert_eq!(value(&house), Some(1.0));

    house.is_printing().await;

    assert_eq!(house.switch("printer", "toggle").await.unwrap_err().0, 400);

    house.a_macro_asks("printer", &json!(false));
    hears_line(&mut house.client, "// A macro asked to switch printer off.").await;
    house.bench.advance(300.0);
    house.is_told("printer", "off").await;

    assert_eq!(value(&house), Some(0.0));
}

#[derive(Clone)]
struct WiredTo(Relay);

impl Kernel for WiredTo {
    fn output_line(
        &self,
        chip: &Path,
        line: u32,
        _is_high_at_first: bool,
    ) -> io::Result<Arc<dyn OutputLine>> {
        assert!(chip.ends_with("dev/gpiochip0") && line == 26);

        Ok(Arc::new(self.clone()))
    }
}

impl OutputLine for WiredTo {
    fn is_high(&self) -> io::Result<bool> {
        Ok(self.0.is_on())
    }

    fn drive(&self, is_high: bool) -> io::Result<()> {
        self.0.is_turned_by_hand(is_high);

        Ok(())
    }
}

#[tokio::test]
async fn a_pin_of_the_computer_is_switched_and_goes_off_by_its_timer() {
    let relay = Relay::start(false).await;
    let folder = tempfile::tempdir().unwrap();
    let start = Moment {
        unix: 0.0,
        since_start: Duration::ZERO,
    };

    let machine = Machine::new(
        folder.path(),
        WiredTo(relay.clone()),
        NoServiceManager,
        Vec::new(),
        start,
    );
    let mut house = House::on(
        Host::new(machine),
        [(
            "light",
            json!({"type": "gpio", "pin": "gpiochip0/gpio26", "timer": 0.1}),
        )],
        |_| {},
        Arrival::Ready,
        quick(),
    )
    .await;

    house.is_told("light", "off").await;

    assert_eq!(
        house.switch("light", "on").await,
        Ok(json!({"light": "on"}))
    );

    relay.becomes(false).await;
    house.is_told("light", "off").await;
}

#[tokio::test]
async fn devices_are_told_and_switched_as_moonraker_does() {
    let (one, two) = (Relay::start(false).await, Relay::start(true).await);

    let mut house = House::with([("one", plain(&one)), ("two", for_prints(plain(&two)))]).await;

    house.is_told("one", "off").await;
    house.is_told("two", "on").await;

    let list = house.bench.get("/machine/device_power/devices").await;

    assert_eq!(
        list,
        (
            200,
            json!({"result": {"devices": [
                {
                    "device": "one",
                    "status": "off",
                    "locked_while_printing": false,
                    "type": "http"
                },
                {
                    "device": "two",
                    "status": "on",
                    "locked_while_printing": true,
                    "type": "http"
                }
            ]}})
        )
    );

    let answer = |path, body: Value| {
        let bench = &house.bench;

        async move {
            let (status, mut answer) = bench.post(path, &body).await;

            assert_eq!(status, 200, "{answer}");
            answer["result"].take()
        }
    };

    assert_eq!(
        answer("/machine/device_power/on?one&three", json!({})).await,
        json!({"one": "on", "three": "device_not_found"})
    );
    assert_eq!(
        house.client.hears(CHANGED).await[0],
        json!({
            "device": "one",
            "status": "on",
            "locked_while_printing": false,
            "type": "http"
        })
    );
    assert_eq!(
        answer(
            "/machine/device_power/off",
            json!({"one": null, "two": null})
        )
        .await,
        json!({"one": "off", "two": "off"})
    );
    assert_eq!(
        answer(
            "/machine/device_power/device?device=two&action=TOGGLE",
            json!({})
        )
        .await,
        json!({"two": "on"})
    );
    assert_eq!(
        house
            .bench
            .get("/machine/device_power/status?one&two")
            .await,
        (200, json!({"result": {"one": "off", "two": "on"}}))
    );
    assert_eq!(
        house
            .bench
            .get("/machine/device_power/device?device=one")
            .await,
        (200, json!({"result": {"one": "off"}}))
    );
}

#[tokio::test]
async fn what_moonraker_refuses_is_refused_in_its_words() {
    let relay = Relay::start(false).await;
    let mut house = House::with([("one", plain(&relay))]).await;

    for (method, params, why) in [
        (GET, json!({"device": "x"}), "No valid device named x"),
        (
            SWITCH,
            json!({"device": "one", "action": "blink"}),
            "Invalid requested action 'blink'",
        ),
        (
            "machine.device_power.on",
            json!({}),
            "No arguments provided",
        ),
    ] {
        assert_eq!(
            house.client.ask(method, params).await,
            Err((400, why.to_owned()))
        );
    }
}

#[tokio::test]
async fn a_configured_device_makes_the_power_component_known() {
    let relay = Relay::start(false).await;
    let mut house = House::with([("one", plain(&relay))]).await;

    let info = house.client.ask("server.info", json!({})).await.unwrap();

    assert!(
        info["components"]
            .as_array()
            .unwrap()
            .contains(&json!("power"))
    );
}

#[tokio::test]
async fn without_a_device_there_is_no_power_component() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;

    let info = client.ask("server.info", json!({})).await.unwrap();

    assert!(
        !info["components"]
            .as_array()
            .unwrap()
            .contains(&json!("power"))
    );
    assert_eq!(
        client.ask(DEVICES, json!({})).await,
        Ok(json!({"devices": []}))
    );
}

#[tokio::test]
async fn a_silent_device_holds_up_neither_the_list_nor_another_device() {
    let (silent, other) = (Relay::start(false).await, Relay::start(false).await);

    silent.falls_silent();

    let limits = Limits {
        power_answer: Duration::from_secs(1),
        ..quick()
    };
    let mut house = House::on(
        Host::new(Machine::absent()),
        [("silent", plain(&silent)), ("other", plain(&other))],
        |_| {},
        Arrival::Ready,
        limits,
    )
    .await;

    let mut waits = house.bench.connect().await;

    let waiting = waits
        .call(SWITCH, json!({"device": "silent", "action": "on"}))
        .await;

    let others = timeout(Duration::from_secs(1), async {
        house.is_told("other", "off").await;
        house.is_told("silent", "init").await;
        house.switch("other", "on").await
    });

    assert_eq!(others.await.unwrap(), Ok(json!({"other": "on"})));

    let (code, why) = waits.reply_to(waiting).await.unwrap_err();

    assert_eq!(code, 400);
    assert_eq!(
        why,
        "power device silent: it took the request and did not answer within 1 s"
    );

    house.is_told("silent", "error").await;
}

#[tokio::test]
async fn a_relay_that_does_not_switch_is_an_error_and_no_print_is_started_behind_it() {
    let relay = Relay::start(false).await;

    relay.is_stuck();

    let mut house = House::with([("printer", for_prints(plain(&relay)))]).await;

    house.is_told("printer", "off").await;

    let why = "power device printer: it was told to switch on and did not";

    assert_eq!(house.print().await, Err((400, why.to_owned())));

    hears_line(
        &mut house.client,
        &format!("!! long.gcode is not printed: {why}"),
    )
    .await;

    assert!(!house.has_printed());
}

#[tokio::test]
async fn a_print_waits_for_klipper_which_is_restarted_once_the_power_is_on() {
    let relay = Relay::start(false).await;
    let fields = with(
        for_prints(plain(&relay)),
        &json!({"restart_klipper_when_powered": true, "restart_delay": 0.05}),
    );
    let mut house = House::on(
        Host::new(Machine::absent()),
        [("printer", fields)],
        |_| {},
        Arrival::Failed("mcu 'mcu': Unable to connect".to_owned()),
        quick(),
    )
    .await;

    house.is_told("printer", "off").await;
    house.bench.write_long_print("long.gcode");

    let start = house
        .client
        .call(START, json!({"filename": "long.gcode"}))
        .await;

    house
        .bench
        .simulator_shows("a restart", |simulator| {
            simulator.scripts().contains(&"FIRMWARE_RESTART".to_owned())
        })
        .await;

    assert!(relay.is_on());
    assert!(!house.has_printed());

    house.bench.come_back_from_restart().await;
    house.client.reply_to(start).await.unwrap();

    assert!(house.has_printed());

    house.is_printing().await;
}

#[tokio::test]
async fn a_print_is_not_started_late_after_a_stop_a_restart_or_a_command() {
    for (method, params) in [
        ("printer.emergency_stop", json!({})),
        ("printer.firmware_restart", json!({})),
        ("printer.gcode.script", json!({"script": "G28"})),
        ("printer.print.cancel", json!({})),
        (SWITCH, json!({"device": "printer", "action": "off"})),
    ] {
        let relay = Relay::start(false).await;
        let mut house = House::on(
            Host::new(Machine::absent()),
            [("printer", for_prints(plain(&relay)))],
            |_| {},
            Arrival::Starting,
            quick(),
        )
        .await;

        house.is_told("printer", "off").await;
        house.bench.write_long_print("long.gcode");

        let start = house
            .client
            .call(START, json!({"filename": "long.gcode"}))
            .await;

        relay.becomes(true).await;

        let mut somebody = house.bench.connect().await;

        let _their_answer = somebody.call(method, params).await;
        let why = house.client.reply_to(start).await.unwrap_err();

        assert_eq!(
            why,
            (
                400,
                "somebody stopped it, sent a command or switched a device meanwhile".to_owned()
            ),
            "{method}"
        );

        house.bench.advance(10.0);
        sleep(LONG_ENOUGH_TO_SEE_NOTHING).await;

        assert!(!house.has_printed(), "{method}");
    }
}

#[tokio::test]
async fn a_print_is_not_started_when_klipper_does_not_come_or_needs_a_restart_nobody_makes() {
    let limits = Limits {
        print_waits_for_power: Duration::from_secs(1),
        ..quick()
    };

    for (arrival, expected) in [
        (Arrival::Starting, "Klipper was not ready within 1 s"),
        (
            Arrival::Failed("mcu 'mcu': Unable to connect".to_owned()),
            "Klipper needs a restart now that the power is on. `restart_klipper_when_powered = \
             true` does that by itself",
        ),
    ] {
        let relay = Relay::start(false).await;
        let mut house = House::on(
            Host::new(Machine::absent()),
            [("printer", for_prints(plain(&relay)))],
            |_| {},
            arrival,
            limits.clone(),
        )
        .await;

        house.is_told("printer", "off").await;

        assert_eq!(house.print().await, Err((400, expected.to_owned())));
        assert!(!house.has_printed());
    }
}

#[tokio::test]
async fn a_second_print_does_not_wait_behind_the_first() {
    let relay = Relay::start(false).await;
    let mut house = House::on(
        Host::new(Machine::absent()),
        [("printer", for_prints(plain(&relay)))],
        |_| {},
        Arrival::Starting,
        quick(),
    )
    .await;

    house.is_told("printer", "off").await;
    house.bench.write_long_print("long.gcode");

    let first = house
        .client
        .call(START, json!({"filename": "long.gcode"}))
        .await;

    relay.becomes(true).await;

    let mut somebody = house.bench.connect().await;

    let second = somebody.ask(START, json!({"filename": "long.gcode"})).await;

    assert_eq!(
        second,
        Err((400, "long.gcode waits for the power already".to_owned()))
    );

    house.bench.simulator.finish_startup().unwrap();
    house.bench.advance(0.25);
    house.client.reply_to(first).await.unwrap();
}

#[tokio::test]
async fn a_queued_job_switches_its_device_on() {
    let relay = Relay::start(false).await;
    let mut house = House::with([("printer", for_prints(plain(&relay)))]).await;

    house.is_told("printer", "off").await;
    house.bench.write_long_print("long.gcode");
    house
        .client
        .ask(
            "server.job_queue.post_job",
            json!({"filenames": ["long.gcode"]}),
        )
        .await
        .unwrap();
    relay.becomes(true).await;

    assert!(!house.has_printed());
}

#[tokio::test]
async fn a_queue_that_loads_at_klippers_start_goes_on_once_the_power_brought_klipper_back() {
    let relay = Relay::start(false).await;
    let limits = Limits {
        load_after_startup: Duration::from_millis(50),
        ..quick()
    };

    let mut house = House::on(
        Host::new(Machine::absent()),
        [("printer", for_prints(plain(&relay)))],
        |config| config.job_queue.load_on_startup = true,
        Arrival::Starting,
        limits,
    )
    .await;

    house.is_told("printer", "off").await;
    house.bench.write_long_print("long.gcode");
    house
        .client
        .ask(
            "server.job_queue.post_job",
            json!({"filenames": ["long.gcode"]}),
        )
        .await
        .unwrap();
    relay.becomes(true).await;

    assert!(!house.has_printed());

    house.bench.simulator.finish_startup().unwrap();
    house.bench.advance(0.25);
    house
        .bench
        .simulator_shows("the print", |simulator| {
            simulator
                .scripts()
                .iter()
                .any(|script| script.starts_with("SDCARD_PRINT_FILE"))
        })
        .await;
}

#[tokio::test]
async fn what_macros_put_off_is_done_with_the_computer_last() {
    let relay = Relay::start(true).await;
    let (computer, host) = Computer::build(false);
    let fields = with(plain(&relay), &json!({"locked_while_printing": true}));

    let mut house = House::on(host, [("printer", fields)], |_| {}, Arrival::Ready, quick()).await;

    house.is_told("printer", "on").await;
    house.print().await.unwrap();
    house.is_printing().await;
    house
        .bench
        .simulator
        .call_remote_method("shutdown_machine", &Map::new())
        .unwrap();
    hears_line(&mut house.client, "// A macro asked to shut this computer").await;
    house.a_macro_asks("printer", &json!("off"));
    hears_line(&mut house.client, "// A macro asked to switch printer off.").await;

    let waiting = house
        .client
        .ask("tiller.power.waiting", json!({}))
        .await
        .unwrap();

    assert_eq!(waiting["waiting"]["change"], "shutdown");
    assert_eq!(waiting["devices"][0]["device"], "printer");

    house.bench.advance(300.0);
    computer.does("shut this computer down").await;

    assert!(!relay.is_on());
}

#[tokio::test]
async fn klipper_shutting_down_switches_a_device_off_and_the_stop_does_not_wait_for_it() {
    let relay = Relay::start(true).await;
    let fields = with(plain(&relay), &json!({"off_when_shutdown": true}));
    let mut house = House::with([("printer", fields)]).await;

    house.is_told("printer", "on").await;
    house
        .client
        .ask("printer.emergency_stop", json!({}))
        .await
        .unwrap();
    relay.becomes(false).await;
}

#[tokio::test]
async fn the_initial_state_is_given_once() {
    let relay = Relay::start(true).await;
    let fields = with(plain(&relay), &json!({"initial_state": false}));
    let mut house = House::with([("printer", fields)]).await;

    relay.becomes(false).await;
    house.is_told("printer", "off").await;
    house.switch("printer", "on").await.unwrap();
    sleep(LONG_ENOUGH_TO_SEE_NOTHING).await;

    assert!(relay.is_on());
}

#[tokio::test]
async fn a_server_that_starts_during_a_print_leaves_the_device_as_it_is() {
    let relay = Relay::start(true).await;
    let mut house = House::with([]).await;

    house.print().await.unwrap();
    house.is_printing().await;

    let fields = with(plain(&relay), &json!({"initial_state": false}));
    let folder = tempfile::tempdir().unwrap();
    let mut config = Config::default();

    config.files.data = Some(folder.path().join("data"));
    config.klippy.socket = Some(house.bench.simulator.path());
    config.power = BTreeMap::from([("printer".to_owned(), section(fields))]);

    let host = reaching_only_this_computer(Host::new(Machine::absent()));
    let app = App::assemble_on(host, config, Registry::default(), quick()).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();

    let serving = tokio::spawn(async move { serve(app, listener, pending()).await });
    let mut client = Client::connect(address, "/websocket").await.unwrap();

    let is_known = timeout(PATIENCE, async {
        while client.ask(DEVICES, json!({})).await.unwrap()["devices"][0]["status"] != "on" {
            sleep(Duration::from_millis(5)).await;
        }
    });

    assert!(is_known.await.is_ok());

    sleep(LONG_ENOUGH_TO_SEE_NOTHING).await;

    assert!(relay.is_on());

    serving.abort();
}

#[tokio::test]
async fn bound_services_go_with_their_device_and_a_print_holds_klippers() {
    let relay = Relay::start(false).await;
    let (computer, host) = Computer::build(false);
    let fields = with(plain(&relay), &json!({"bound_services": ["klipper"]}));

    let mut house = House::on(host, [("printer", fields)], |_| {}, Arrival::Ready, quick()).await;

    house.is_told("printer", "off").await;
    house.switch("printer", "on").await.unwrap();

    assert_eq!(computer.done(), ["start klipper"]);

    house.print().await.unwrap();
    house.is_printing().await;

    assert_eq!(house.switch("printer", "off").await.unwrap_err().0, 400);
    assert!(relay.is_on());
    assert_eq!(computer.done(), ["start klipper"]);
}

#[tokio::test]
async fn a_timer_switches_a_pin_off_again() {
    let fields = json!({
        "type": "klipper_device",
        "object_name": "output_pin supply",
        "timer": 0.1
    });
    let mut house = House::with([("light", fields)]).await;

    house.is_told("light", "off").await;

    assert_eq!(
        house.switch("light", "on").await,
        Ok(json!({"light": "on"}))
    );

    house.is_told("light", "off").await;
}

#[tokio::test]
async fn what_somebody_switches_by_hand_is_told_when_it_is_looked_at() {
    let relay = Relay::start(false).await;
    let mut house = House::with([("printer", plain(&relay))]).await;

    house.is_told("printer", "off").await;
    relay.is_turned_by_hand(true);

    assert_eq!(
        house.client.ask(GET, json!({"device": "printer"})).await,
        Ok(json!({"printer": "on"}))
    );
    assert_eq!(house.client.hears(CHANGED).await[0]["status"], "on");
}

#[tokio::test]
async fn a_macro_switches_what_is_not_locked_at_once_and_is_told_what_is_wrong() {
    let relay = Relay::start(false).await;
    let mut house = House::with([("light", plain(&relay))]).await;

    house.is_told("light", "off").await;
    house.print().await.unwrap();
    house.is_printing().await;
    house.a_macro_asks("light", &json!("on"));
    relay.becomes(true).await;
    house.a_macro_asks("light", &json!("off"));
    relay.becomes(false).await;
    house.a_macro_asks("lihgt", &json!("off"));
    hears_line(
        &mut house.client,
        "!! set_device_power: No valid device named lihgt",
    )
    .await;
    house.a_macro_asks("light", &json!("dim"));
    hears_line(
        &mut house.client,
        "!! set_device_power: Invalid requested action 'dim'",
    )
    .await;
}

#[tokio::test]
async fn no_password_and_no_address_with_one_is_told_to_a_client() {
    let relay = Relay::start(false).await;
    let address = relay.address;
    let wrong = "a-password-nobody-may-see";

    let mut house = House::with([
        (
            "plug",
            json!({"type": "tasmota", "address": address.to_string(), "password": wrong}),
        ),
        (
            "relay",
            json!({
                "type": "http",
                "on_url": format!("http://{address}/plain/on?key={wrong}"),
                "off_url": format!("http://{address}/plain/off?key={wrong}"),
                "status_url": format!("http://{address}/plain/state?key={wrong}"),
            }),
        ),
    ])
    .await;

    house.is_told("plug", "error").await;

    let config = house.client.ask("server.config", json!({})).await.unwrap();
    let refused = house.switch("plug", "on").await.unwrap_err();

    assert_eq!(
        refused,
        (400, "power device plug: it refused the login".to_owned())
    );
    assert!(!config.to_string().contains(wrong), "{config}");
    assert!(config["config"]["power"]["plug"].is_object(), "{config}");
    assert!(
        !format!("{:?}", house.bench.app.config()).contains(wrong),
        "it shows in Debug"
    );
}
