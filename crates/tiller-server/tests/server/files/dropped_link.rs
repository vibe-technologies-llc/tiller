use std::{convert::Infallible, fs, future::pending, process, sync::Arc, time::Duration};

use parking_lot::Mutex;
use serde_json::{Value, json};
use tempfile::TempDir;
use tiller_machine::{
    AllowedServices, Answer, Machine, Moment, NoKernel, PowerAction, Service, ServiceAction,
    ServiceManager, Unit,
};
use tiller_protocol::{KlippyState, objects::JobState};
use tiller_server::{CurrentPrint, Host, Limits, PrintStage};
use tiller_sim::Arrival;
use tokio::time::{sleep, timeout};

use crate::files::{
    printer::{LONG_PRINT, PATIENCE, Printer},
    printing::{attempts_on_the_print, the_print_keeps_its_file},
};

const AN_HOUR: Duration = Duration::from_hours(1);
const OUT_OF_REACH: &str =
    "Refused during a print: job/now.gcode may still be printing, but Klipper is out of reach";

struct PretendManager {
    done: Arc<Mutex<Vec<String>>>,
}

impl ServiceManager for PretendManager {
    fn loaded<'a>(&'a self, _allowed: &'a AllowedServices) -> Answer<'a, Vec<Unit>> {
        Box::pin(async { Ok(Vec::new()) })
    }

    fn follow<'a>(
        &'a self,
        _allowed: &'a AllowedServices,
        _tell: &'a (dyn Fn(Unit) + Send + Sync),
    ) -> Answer<'a, Infallible> {
        Box::pin(pending())
    }

    fn last_run<'a>(&'a self, _service: &'a Service) -> Answer<'a, String> {
        Box::pin(async { Ok(String::new()) })
    }

    fn act<'a>(&'a self, _action: ServiceAction, _service: &'a Service) -> Answer<'a, ()> {
        Box::pin(async { Ok(()) })
    }

    fn power(&self, action: PowerAction) -> Answer<'_, ()> {
        self.done.lock().push(action.to_string());

        Box::pin(async { Ok(()) })
    }

    fn may_power(&self) -> Answer<'_, bool> {
        Box::pin(async { Ok(true) })
    }

    fn virtualization(&self) -> Answer<'_, String> {
        Box::pin(async { Ok(String::new()) })
    }
}

pub struct Computer {
    root: TempDir,
    done: Arc<Mutex<Vec<String>>>,
}

impl Computer {
    pub fn that_sees_klipper() -> Self {
        let computer = Self::that_sees_no_processes();

        computer.boots("first boot");
        computer.runs_klipper_since(4711);
        computer
    }

    fn that_sees_no_processes() -> Self {
        Self {
            root: tempfile::tempdir().unwrap(),
            done: Arc::default(),
        }
    }

    pub fn host(&self) -> Host {
        let manager = PretendManager {
            done: Arc::clone(&self.done),
        };
        let start = Moment {
            unix: 0.0,
            since_start: Duration::ZERO,
        };

        Host::new(Machine::new(
            self.root.path(),
            NoKernel,
            manager,
            Vec::new(),
            start,
        ))
    }

    pub fn boots(&self, id: &str) {
        self.write("proc/sys/kernel/random/boot_id", id);
    }

    fn runs_klipper_since(&self, ticks: u64) {
        self.write(
            &format!("proc/{}/stat", process::id()),
            &format!("1 (python) S 1 1 1 0 -1 0 0 0 0 0 0 0 0 0 20 0 1 0 {ticks} 0 0\n"),
        );
    }

    pub fn loses_klipper(&self) {
        fs::remove_dir_all(self.root.path().join(format!("proc/{}", process::id()))).unwrap();
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.root.path().join(path);

        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn reboots(&self) -> usize {
        self.done.lock().len()
    }
}

pub fn attentive() -> Limits {
    Limits {
        look_for_klipper_every: Duration::from_millis(5),
        ..Limits::default()
    }
}

async fn printing_on(computer: &Computer) -> Printer {
    let printer = Printer::start_beside_klipper_on(computer.host(), attentive()).await;

    printer.put("gcodes/job/now.gcode", LONG_PRINT);
    printer.put("gcodes/other.gcode", "G28");
    printer.starts_to_print("job/now.gcode").await;
    printer
}

async fn reboot(printer: &Printer) -> (u16, Value) {
    let reply = printer.json("POST /machine/reboot", json!({})).await;

    (reply.status, reply.json())
}

async fn everything_is_refused(printer: &Printer, computer: &Computer) {
    let (status, refusal) = reboot(printer).await;

    assert_eq!(status, 400);
    assert_eq!(refusal["error"]["message"], OUT_OF_REACH);
    assert_eq!(computer.reboots(), 0);

    the_print_keeps_its_file(printer).await;
}

async fn everything_is_allowed(printer: &Printer, computer: &Computer) {
    assert_eq!(reboot(printer).await.0, 200);
    assert_eq!(computer.reboots(), 1);

    let statuses = attempts_on_the_print(printer)
        .await
        .iter()
        .map(|reply| reply.status)
        .collect::<Vec<_>>();

    assert_eq!(statuses[..3], [201, 201, 200]);
    assert_eq!(printer.names("gcodes"), ["other.gcode"]);
}

async fn is_let_go(printer: &Printer) {
    let over = async {
        while printer.app.print().current().is_some() {
            sleep(Duration::from_millis(5)).await;
        }
    };

    timeout(PATIENCE, over).await.unwrap();
}

pub async fn is_still_held_after_many_looks(printer: &Printer) {
    sleep(Duration::from_millis(100)).await;

    assert_eq!(
        printer.app.print().current(),
        Some(CurrentPrint {
            stage: PrintStage::OutOfReach,
            file: Some("job/now.gcode".into()),
        })
    );
}

#[tokio::test]
async fn a_print_counts_without_the_link_and_after_a_restart_until_klipper_says_it_is_over() {
    let computer = Computer::that_sees_klipper();
    let printer = printing_on(&computer).await;

    printer.cut_the_link().await;
    everything_is_refused(&printer, &computer).await;

    let printer = printer.started_anew_on(computer.host(), attentive()).await;

    everything_is_refused(&printer, &computer).await;
    is_still_held_after_many_looks(&printer).await;

    printer.klipper().advance(Duration::from_secs(1)).unwrap();
    printer.mend_the_link();
    printer.sees_job(JobState::Printing).await;

    the_print_keeps_its_file(&printer).await;

    printer.cut_the_link().await;
    printer.klipper().advance(AN_HOUR).unwrap();
    everything_is_refused(&printer, &computer).await;

    printer.mend_the_link();
    printer.sees_job(JobState::Complete).await;
    everything_is_allowed(&printer, &computer).await;

    printer.cut_the_link().await;

    let printer = printer.started_anew_on(computer.host(), attentive()).await;

    assert_eq!(printer.app.print().current(), None);
}

#[tokio::test]
async fn a_print_is_over_once_klippers_process_is_gone() {
    let computer = Computer::that_sees_klipper();
    let printer = printing_on(&computer).await;

    printer.knows_the_process_that_prints().await;
    printer.cut_the_link().await;
    is_still_held_after_many_looks(&printer).await;
    computer.loses_klipper();
    is_let_go(&printer).await;
    everything_is_allowed(&printer, &computer).await;
}

#[tokio::test]
async fn a_print_is_over_when_its_klipper_went_while_we_were_away() {
    let another_took_its_number: fn(&Computer) = |computer| computer.runs_klipper_since(4712);
    let the_host_started_again: fn(&Computer) = |computer| computer.boots("second boot");

    for happens in [another_took_its_number, the_host_started_again] {
        let computer = Computer::that_sees_klipper();
        let printer = printing_on(&computer).await;

        printer.knows_the_process_that_prints().await;
        printer.cut_the_link().await;
        everything_is_refused(&printer, &computer).await;

        let stopped = printer.stopped_while(|_klipper| happens(&computer)).await;
        let printer = stopped.started(computer.host(), attentive()).await;

        is_let_go(&printer).await;
        everything_is_allowed(&printer, &computer).await;
    }
}

#[tokio::test]
async fn a_print_of_a_klipper_out_of_sight_is_held_for_a_time_that_a_restart_does_not_extend() {
    let computer = Computer::that_sees_no_processes();
    let printer = printing_on(&computer).await;
    let limits = Limits {
        print_out_of_sight: Duration::from_millis(100),
        ..attentive()
    };

    printer.cut_the_link().await;
    is_still_held_after_many_looks(&printer).await;
    everything_is_refused(&printer, &computer).await;

    let printer = printer.started_anew_on(computer.host(), limits).await;

    is_let_go(&printer).await;
    everything_is_allowed(&printer, &computer).await;
}

#[tokio::test]
async fn a_klipper_that_comes_back_without_the_print_ends_it() {
    let computer = Computer::that_sees_klipper();
    let printer = printing_on(&computer).await;

    printer.klipper().vanish().unwrap();
    printer.reaches(KlippyState::Disconnected).await;
    everything_is_refused(&printer, &computer).await;
    printer.klipper().come_back(Arrival::Starting).unwrap();
    printer.reaches(KlippyState::Startup).await;
    everything_is_allowed(&printer, &computer).await;
}

#[tokio::test]
async fn a_start_whose_answer_was_lost_with_the_link_counts_as_a_print() {
    let computer = Computer::that_sees_klipper();
    let printer = Printer::start_beside_klipper_on(computer.host(), attentive()).await;
    let mut client = printer.connect().await;

    printer.put("gcodes/job/now.gcode", LONG_PRINT);
    printer.put("gcodes/other.gcode", "G28");
    client
        .send("printer.gcode.script", json!({"script": "M109 S200"}))
        .await;
    client
        .send("printer.print.start", json!({"filename": "job/now.gcode"}))
        .await;
    timeout(
        PATIENCE,
        printer
            .klipper()
            .until(|klipper| klipper.scripts().len() == 2),
    )
    .await
    .unwrap();

    printer.cut_the_link().await;
    is_still_held_after_many_looks(&printer).await;
    everything_is_refused(&printer, &computer).await;
    drop(client);

    let printer = printer.started_anew_on(computer.host(), attentive()).await;

    everything_is_refused(&printer, &computer).await;
}

#[tokio::test]
async fn stopping_and_cancelling_are_never_refused_for_a_print() {
    let computer = Computer::that_sees_klipper();
    let printer = printing_on(&computer).await;

    printer.cut_the_link().await;

    for line in ["POST /printer/emergency_stop", "POST /printer/print/cancel"] {
        assert_eq!(printer.json(line, json!({})).await.status, 503, "{line}");
    }
}
