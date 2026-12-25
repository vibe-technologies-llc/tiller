use std::{fs, future::pending, net::SocketAddr, sync::Arc};

use serde_json::{Value, json};
use tempfile::TempDir;
use tiller_config::Config;
use tiller_machine::Machine;
use tiller_protocol::objects::JobState;
use tiller_server::{App, Host, Limits, Registry, serve};
use tokio::{
    net::TcpListener,
    task::{JoinHandle, yield_now},
    time::timeout,
};

use crate::printer::{
    bench::{Client, PATIENCE, SCRIPT, SUBSCRIBE, job_of},
    pretend_firmware::{HEAT_UP, NOBODY_ELSE_FOLLOWS, PretendFirmware, SHUTDOWN},
};

const START: &str = "printer.print.start";
const DONE: &str = "ok";

struct Bench {
    firmware: PretendFirmware,
    address: SocketAddr,
    serving: JoinHandle<()>,
    _folder: TempDir,
}

impl Drop for Bench {
    fn drop(&mut self) {
        self.serving.abort();
    }
}

impl Bench {
    async fn with_a_file() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let gcodes = folder.path().join("data/gcodes");

        fs::create_dir_all(&gcodes).unwrap();
        fs::write(gcodes.join("benchy.gcode"), "G28\nG1 X10\n").unwrap();

        let mut config = Config::default();

        config.files.data = Some(folder.path().join("data"));
        config.files.klipper = Some(folder.path().join("klipper"));
        config.klippy.socket = Some(folder.path().join("nobody.sock"));

        let firmware = PretendFirmware::ready_to_print_from(gcodes);
        let app = App::assemble_without_klipper(
            Arc::new(firmware.clone()),
            Host::new(Machine::absent()),
            config,
            Registry::default(),
            Limits::default(),
        )
        .unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();

        Self {
            firmware,
            address,
            serving: tokio::spawn(async move {
                serve(app, listener, pending()).await.unwrap();
            }),
            _folder: folder,
        }
    }

    async fn connect(&self) -> Client {
        Client::connect(self.address, "/websocket").await.unwrap()
    }

    async fn printing(&self) -> Client {
        let mut client = self.connect().await;

        client
            .ask(START, json!({"filename": "benchy.gcode"}))
            .await
            .unwrap();
        history_tells(&mut client, "added").await;
        client
    }
}

async fn history_tells(client: &mut Client, action: &str) -> Value {
    loop {
        let mut told = client.hears("notify_history_changed").await;

        if told[0]["action"] == action {
            return told[0]["job"].take();
        }
    }
}

#[tokio::test]
async fn a_firmware_without_a_socket_runs_a_print_through_tillerd() {
    let bench = Bench::with_a_file().await;
    let mut client = bench.connect().await;
    let mut onlooker = bench.connect().await;
    let file = json!({"filename": "benchy.gcode"});

    let info = client.ask("printer.info", json!({})).await.unwrap();
    let server = onlooker.ask("server.info", json!({})).await.unwrap();
    let mut seen = client.subscribe(json!({"print_stats": null})).await;

    assert_eq!(info["software_version"], "pretend-1");
    assert_eq!(server["klippy_state"], "ready");
    assert_eq!(job_of(&seen), JobState::Standby);

    assert_eq!(client.ask(START, file.clone()).await, Ok(json!(DONE)));

    history_tells(&mut onlooker, "added").await;
    client
        .follow(&mut seen, |seen| job_of(seen) == JobState::Printing)
        .await;

    let (code, refused) = client.ask(START, file).await.unwrap_err();

    assert_eq!(code, 400);
    assert!(refused.contains("benchy.gcode is printing"), "{refused}");

    assert_eq!(
        client.ask("printer.print.pause", json!({})).await,
        Ok(json!(DONE))
    );

    client
        .follow(&mut seen, |seen| job_of(seen) == JobState::Paused)
        .await;

    assert_eq!(
        client.ask("printer.print.pause", json!({})).await,
        Err((400, "The print is not printing".to_owned()))
    );
    assert_eq!(
        client.ask("printer.print.resume", json!({})).await,
        Ok(json!(DONE))
    );

    bench.firmware.prints_for(90.0);
    bench.firmware.finishes();

    let job = history_tells(&mut onlooker, "finished").await;

    assert_eq!(job["filename"], "benchy.gcode");
    assert_eq!(job["status"], "completed");
    assert_eq!(job["print_duration"], 90.0);
    assert_eq!(
        bench.firmware.scripts(),
        ["SDCARD_PRINT_FILE FILENAME=\"benchy.gcode\""]
    );
}

#[tokio::test]
async fn a_subscription_cut_off_by_klipper_leaving_keeps_the_one_before() {
    let bench = Bench::with_a_file().await;
    let mut client = bench.connect().await;

    client.subscribe(json!({"print_stats": null})).await;

    let mut held = bench.firmware.holds_subscriptions();
    let cut_off = client
        .call(SUBSCRIBE, json!({"objects": {"extruder": null}}))
        .await;
    let release = held.recv().await.unwrap();

    bench.firmware.loses_klipper();
    release.send(()).unwrap();

    assert_eq!(
        client.reply_to(cut_off).await,
        Err((503, "Klippy Host not connected".to_owned()))
    );

    bench.firmware.finds_klipper_again();
    bench.firmware.prints_for(90.0);

    let (update, _) = client.next_update().await;

    assert_eq!(
        update.raw("print_stats"),
        Some(&json!({"total_duration": 90.0, "print_duration": 90.0}))
    );
}

#[tokio::test]
async fn of_two_subscriptions_under_way_the_later_call_wins_even_if_it_is_answered_first() {
    let bench = Bench::with_a_file().await;
    let mut client = bench.connect().await;
    let mut held = bench.firmware.holds_subscriptions();

    let earlier = client
        .call(SUBSCRIBE, json!({"objects": {"print_stats": null}}))
        .await;
    let release_earlier = held.recv().await.unwrap();
    let later = client
        .call(SUBSCRIBE, json!({"objects": {"extruder": null}}))
        .await;
    let release_later = held.recv().await.unwrap();

    release_later.send(()).unwrap();
    client.reply_to(later).await.unwrap();
    release_earlier.send(()).unwrap();
    client.reply_to(earlier).await.unwrap();

    bench.firmware.change(json!({
        "print_stats": {"total_duration": 5.0},
        "extruder": {"target": 200.0}
    }));

    let (update, _) = client.next_update().await;

    assert_eq!(update.raw("extruder"), Some(&json!({"target": 200.0})));
    assert_eq!(update.raw("print_stats"), None);
}

#[tokio::test]
async fn a_print_without_klipper_is_cancelled() {
    let bench = Bench::with_a_file().await;
    let mut client = bench.printing().await;

    assert_eq!(
        client.ask("printer.print.cancel", json!({})).await,
        Ok(json!(DONE))
    );
    assert_eq!(
        history_tells(&mut client, "finished").await["status"],
        "cancelled"
    );
}

#[tokio::test]
async fn a_print_without_klipper_is_stopped_while_a_script_runs() {
    let bench = Bench::with_a_file().await;
    let mut client = bench.printing().await;

    let heating = client.call(SCRIPT, json!({"script": HEAT_UP})).await;

    assert_eq!(
        client.ask("printer.emergency_stop", json!({})).await,
        Ok(json!(DONE))
    );
    assert_eq!(
        client.reply_to(heating).await,
        Err((400, SHUTDOWN.to_owned()))
    );

    client.hears("notify_klippy_shutdown").await;

    let server = client.ask("server.info", json!({})).await.unwrap();

    assert_eq!(server["klippy_state"], "shutdown");
}

#[tokio::test]
async fn output_and_calls_of_macros_arrive_without_klipper() {
    let bench = Bench::with_a_file().await;
    let mut agent = bench.connect().await;
    let method = "connection.register_remote_method";
    let arguments = json!({"frequency": 300});

    agent.run("M117 hello").await.unwrap();

    assert_eq!(
        agent.hears("notify_gcode_response").await,
        json!(["echo: M117 hello"])
    );

    agent.introduce("beeper", "agent").await.unwrap();
    agent
        .ask(method, json!({"method_name": "beep"}))
        .await
        .unwrap();
    bench.firmware.a_macro_calls("beep", &arguments);

    assert_eq!(agent.hears("beep").await, arguments);
}

#[tokio::test]
async fn who_leaves_is_no_longer_followed_for() {
    let bench = Bench::with_a_file().await;
    let mut client = bench.connect().await;

    let told = client.subscribe(json!({NOBODY_ELSE_FOLLOWS: null})).await;

    assert_eq!(told.raw(NOBODY_ELSE_FOLLOWS), Some(&json!({"tone": 440})));
    assert!(bench.firmware.is_followed(NOBODY_ELSE_FOLLOWS));

    client.leave().await;

    let is_let_go = timeout(PATIENCE, async {
        while bench.firmware.is_followed(NOBODY_ELSE_FOLLOWS) {
            yield_now().await;
        }
    });

    assert!(is_let_go.await.is_ok());
}

#[tokio::test]
async fn what_is_klippers_alone_is_not_there_without_it() {
    let bench = Bench::with_a_file().await;
    let mut client = bench.connect().await;

    let bridge = Client::connect(bench.address, "/klippysocket").await;
    let passed_through = client
        .ask("printer.bed_mesh.dump_mesh", json!({}))
        .await
        .unwrap_err();

    assert_eq!(bridge.err(), Some(404));
    assert_eq!(passed_through.0, -32601);
}
