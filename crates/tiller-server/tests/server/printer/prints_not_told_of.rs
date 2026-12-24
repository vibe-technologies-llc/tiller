use std::{fs, path::PathBuf, process, time::Duration};

use serde_json::{Map, Value, json};
use tempfile::TempDir;
use tiller_klippy::Klippy;
use tiller_protocol::KlippyState;
use tiller_server::{Host, Limits};
use tiller_sim::{Arrival, Simulator};
use tokio::time::timeout;

use crate::printer::{
    bench::{Bench, Client, PATIENCE},
    host::{Computer, DONE, REBOOT_FROM_A_MACRO, RESTART, START, STOP, bench_on, hears_line, of},
};

const LONG_PRINT: &str = "G28\nG1 X200 F300\nG1 X0\nG1 X200\nG1 X0\n";
const PROCESS_OF_THE_OTHER: &str = "proc/4711";

pub async fn prints_past_tillerd(socket: PathBuf, file: &str) {
    let display = Klippy::start(socket);
    let command = json!(format!("SDCARD_PRINT_FILE FILENAME={file}"));
    let params = Map::from_iter([("script".to_owned(), command)]);

    timeout(
        PATIENCE,
        display
            .watch()
            .wait_for(|snapshot| snapshot.state == KlippyState::Ready),
    )
    .await
    .unwrap()
    .unwrap();
    display.call("gcode/script", &params).await.unwrap();
}

async fn impatient_bench_on(host: Host) -> Bench {
    let limits = Limits {
        klipper_says_whether_it_prints: Duration::from_millis(50),
        ..Limits::default()
    };
    let bench = Bench::start_on(host, Arrival::Ready, limits).await;

    bench.reaches(KlippyState::Ready).await;
    bench
}

pub struct AnotherPrinter {
    simulator: Simulator,
    _folder: TempDir,
}

impl AnotherPrinter {
    pub fn beside(computer: &Computer, arrival: Arrival) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let gcodes = folder.path().join("gcodes");
        let socket = folder.path().join("klippy_2.sock");

        fs::create_dir(&gcodes).unwrap();
        fs::write(gcodes.join("vase.gcode"), LONG_PRINT).unwrap();

        let simulator = Simulator::start(&socket, gcodes, arrival).unwrap();

        computer.write(
            &format!("{PROCESS_OF_THE_OTHER}/cgroup"),
            "0::/system.slice/klipper-2.service\n",
        );
        says_it_runs(computer, &format!("-a\0{}\0", socket.display()));

        Self {
            simulator,
            _folder: folder,
        }
    }

    pub async fn prints(&self) {
        prints_past_tillerd(self.simulator.path(), "vase.gcode").await;
    }
}

fn says_it_runs(computer: &Computer, options: &str) {
    computer.write(
        &format!("{PROCESS_OF_THE_OTHER}/cmdline"),
        &format!("python\0/home/pi/klipper/klippy/klippy.py\0printer_2.cfg\0{options}"),
    );
}

async fn all_are_refused(client: &mut Client, calls: &[(&str, Value)], words: &str) {
    for (method, params) in calls {
        assert_eq!(
            client.ask(method, params.clone()).await,
            Err((400, words.to_owned())),
            "{method} {params}"
        );
    }
}

async fn all_are_done(client: &mut Client, calls: &[(&str, Value)]) {
    for (method, params) in calls {
        assert_eq!(
            client.ask(method, params.clone()).await,
            Ok(json!(DONE)),
            "{method} {params}"
        );
    }
}

fn whatever_ends_the_others_print() -> [(&'static str, Value); 5] {
    [
        (RESTART, of("klipper-2")),
        (STOP, of("klipper-2")),
        (RESTART, of("klipper_mcu")),
        ("machine.reboot", json!({})),
        ("machine.shutdown", json!({})),
    ]
}

#[tokio::test]
async fn a_print_begun_at_the_display_a_moment_ago_refuses_what_would_end_it() {
    let (computer, host) = Computer::build(false);
    let bench = bench_on(host).await;
    let mut client = bench.connect().await;
    let backup = json!({"filename": "one.db"});

    client
        .ask("server.database.post_backup", backup.clone())
        .await
        .unwrap();
    bench.write_long_print("long.gcode");
    prints_past_tillerd(bench.simulator.path(), "long.gcode").await;

    assert_eq!(bench.app.print().current(), None);

    all_are_refused(
        &mut client,
        &[
            ("printer.restart", json!({})),
            ("printer.firmware_restart", json!({})),
            ("tiller.printer.save_config", json!({})),
            ("tiller.printer.save_config", json!({"z_offset": "endstop"})),
            (START, of("klipper")),
            (STOP, of("klipper")),
            (RESTART, of("klipper")),
            ("machine.reboot", json!({})),
            ("machine.shutdown", json!({})),
            ("machine.peripherals.canbus", json!({})),
            ("server.database.restore", backup),
            ("server.database.compact", json!({})),
            ("server.database.post_backup", json!({"filename": "two.db"})),
        ],
        "Refused during a print: long.gcode is printing",
    )
    .await;

    assert_eq!(bench.app.print().current(), None);
    assert_eq!(computer.done(), Vec::<String>::new());
    assert_eq!(
        bench.simulator.scripts(),
        ["SDCARD_PRINT_FILE FILENAME=long.gcode"]
    );
}

#[tokio::test]
async fn a_print_that_ended_in_a_shutdown_does_not_stand_in_the_way_of_a_restart() {
    let (computer, host) = Computer::build(false);
    let bench = bench_on(host).await;
    let mut client = bench.connect().await;

    bench.write_long_print("long.gcode");
    prints_past_tillerd(bench.simulator.path(), "long.gcode").await;
    bench.advance(5.0);
    bench.simulator.shut_down("Lost communication").unwrap();
    bench.advance(0.25);
    bench.reaches(KlippyState::Shutdown).await;
    all_are_done(&mut client, &[(RESTART, of("klipper"))]).await;

    let restarting = client.call("printer.firmware_restart", json!({})).await;

    bench
        .simulator_shows("the restart", |simulator| {
            simulator.scripts().contains(&"FIRMWARE_RESTART".to_owned())
        })
        .await;
    bench.come_back_from_restart().await;

    assert_eq!(client.reply_to(restarting).await, Ok(json!(DONE)));
    assert_eq!(computer.done(), ["restart klipper"]);
}

#[tokio::test]
async fn a_klipper_that_is_gone_is_restarted() {
    let (computer, host) = Computer::build(false);
    let bench = bench_on(host).await;
    let mut client = bench.connect().await;

    bench.simulator.vanish().unwrap();
    bench.reaches(KlippyState::Disconnected).await;
    all_are_done(
        &mut client,
        &[(RESTART, of("klipper")), ("machine.reboot", json!({}))],
    )
    .await;

    assert_eq!(
        computer.done(),
        ["restart klipper", "restart this computer"]
    );
}

#[tokio::test]
async fn a_klipper_that_does_not_answer_holds_up_a_restart_only_for_a_moment() {
    let (computer, host) = Computer::build(false);

    let bench = impatient_bench_on(host).await;
    let mut client = bench.connect().await;

    bench.simulator.fall_silent();

    client.call("printer.firmware_restart", json!({})).await;
    all_are_done(
        &mut client,
        &[(RESTART, of("klipper")), ("machine.reboot", json!({}))],
    )
    .await;

    assert_eq!(
        computer.done(),
        ["restart klipper", "restart this computer"]
    );

    bench.simulator.speak_again();
    bench
        .simulator_shows("the restart", |simulator| {
            simulator.scripts() == ["FIRMWARE_RESTART"]
        })
        .await;
}

#[tokio::test]
async fn nothing_ends_the_print_of_another_printer_on_the_same_host() {
    let (computer, host) = Computer::build(false);
    let bench = bench_on(host).await;
    let mut client = bench.connect().await;
    let another = AnotherPrinter::beside(&computer, Arrival::Ready);

    another.prints().await;
    all_are_refused(
        &mut client,
        &whatever_ends_the_others_print(),
        "Refused during a print of klipper-2: vase.gcode is printing",
    )
    .await;
    client.run(REBOOT_FROM_A_MACRO).await.unwrap();
    hears_line(
        &mut client,
        "!! A macro asked to restart this computer. That is not done: Refused during a print of \
         klipper-2",
    )
    .await;

    assert_eq!(computer.done(), Vec::<String>::new());

    all_are_done(
        &mut client,
        &[(RESTART, of("klipper")), (RESTART, of("crowsnest"))],
    )
    .await;

    assert_eq!(computer.done(), ["restart klipper", "restart crowsnest"]);
}

#[tokio::test]
async fn another_printer_that_does_not_print_stands_in_nobodys_way() {
    for arrival in [
        Arrival::Ready,
        Arrival::Starting,
        Arrival::Failed("broken".to_owned()),
    ] {
        let (computer, host) = Computer::build(false);
        let bench = bench_on(host).await;
        let mut client = bench.connect().await;
        let _another = AnotherPrinter::beside(&computer, arrival);

        all_are_done(&mut client, &whatever_ends_the_others_print()).await;

        assert_eq!(computer.done().len(), 5);
    }
}

#[tokio::test]
async fn another_printer_that_shut_down_in_its_print_or_was_stopped_is_started_again() {
    let (computer, host) = Computer::build(false);
    let bench = bench_on(host).await;
    let mut client = bench.connect().await;
    let another = AnotherPrinter::beside(&computer, Arrival::Ready);

    another.prints().await;
    another.simulator.shut_down("Lost communication").unwrap();
    all_are_done(&mut client, &whatever_ends_the_others_print()).await;
    another.simulator.vanish().unwrap();
    computer.forget(PROCESS_OF_THE_OTHER);
    all_are_done(&mut client, &[(START, of("klipper-2"))]).await;

    assert_eq!(
        computer.done().last().map(String::as_str),
        Some("start klipper-2")
    );
}

#[tokio::test]
async fn another_printer_that_cannot_be_asked_counts_as_printing_and_it_is_said_why() {
    let (computer, host) = Computer::build(false);
    let bench = bench_on(host).await;
    let mut client = bench.connect().await;
    let another = AnotherPrinter::beside(&computer, Arrival::Ready);
    let socket = another.simulator.path();

    fs::remove_file(&socket).unwrap();
    all_are_refused(
        &mut client,
        &whatever_ends_the_others_print(),
        &format!(
            "Refused, since klipper-2 may be printing: could not connect to klippy at {}: No such \
             file or directory (os error 2)",
            socket.display()
        ),
    )
    .await;
    says_it_runs(&computer, "");
    all_are_refused(
        &mut client,
        &whatever_ends_the_others_print(),
        "Refused, since klipper-2 may be printing: its command line names no API socket",
    )
    .await;

    assert_eq!(computer.done(), Vec::<String>::new());
}

#[tokio::test]
async fn another_printer_that_does_not_answer_counts_as_printing_too() {
    let (computer, host) = Computer::build(false);
    let bench = impatient_bench_on(host).await;
    let mut client = bench.connect().await;
    let another = AnotherPrinter::beside(&computer, Arrival::Ready);

    another.simulator.fall_silent();
    all_are_refused(
        &mut client,
        &[(RESTART, of("klipper-2")), ("machine.reboot", json!({}))],
        "Refused, since klipper-2 may be printing: it does not answer",
    )
    .await;

    assert_eq!(computer.done(), Vec::<String>::new());
}

#[tokio::test]
async fn a_klipper_whose_process_was_never_seen_is_known_as_ours_by_its_socket() {
    let (computer, host) = Computer::build(false);

    computer.forget(&format!("proc/{}", process::id()));

    let bench = impatient_bench_on(host).await;

    bench.simulator.fall_silent();
    computer.write("proc/812/cgroup", "0::/system.slice/klipper.service\n");
    computer.write(
        "proc/812/cmdline",
        &format!(
            "python\0klippy.py\0-a\0{}\0",
            bench.simulator.path().display()
        ),
    );

    let mut client = bench.connect().await;

    all_are_done(
        &mut client,
        &[(RESTART, of("klipper")), ("machine.reboot", json!({}))],
    )
    .await;

    assert_eq!(bench.app.host().machine().klippers_unit(), None);
}

#[tokio::test]
async fn the_can_bus_is_not_asked_while_a_printer_that_may_share_it_prints() {
    const CAN_BUS: &str = "machine.peripherals.canbus";

    let (computer, host) = Computer::build(false);
    let bench = bench_on(host).await;
    let mut client = bench.connect().await;
    let another = AnotherPrinter::beside(&computer, Arrival::Ready);

    let while_it_stands = client.ask(CAN_BUS, json!({})).await;

    another.prints().await;

    assert_eq!(while_it_stands, Ok(json!({"can_uuids": []})));

    all_are_refused(
        &mut client,
        &[
            (CAN_BUS, json!({})),
            (CAN_BUS, json!({"interface": "can1"})),
        ],
        "Refused during a print of klipper-2: vase.gcode is printing",
    )
    .await;
}
