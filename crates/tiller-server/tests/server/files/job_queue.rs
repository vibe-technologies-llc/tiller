use std::{
    collections::{BTreeSet, VecDeque},
    mem,
    time::Duration,
};

use serde_json::{Value, json};
use tiller_config::Config;
use tiller_protocol::{
    KlippyState, StatusTree,
    objects::{JobState, PRINT_STATS},
};
use tiller_server::Limits;
use tiller_sim::Arrival;
use tokio::time::{sleep, timeout};

use crate::files::{
    dropped_link::{Computer, attentive},
    printer::{Client, Form, PATIENCE, Printer, no_computer},
};

const AN_HOUR: Duration = Duration::from_hours(1);
const A_MOMENT: Duration = Duration::from_secs(5);
const WARMING: &str = "M109 S200";
const STARTED_AGAIN: &str = "// Job queue paused: tillerd started again";

fn automatic() -> Config {
    let mut config = Config::default();

    config.job_queue.automatic_transition = true;
    config
}

fn waiting_an_hour_between_jobs() -> Config {
    let mut config = automatic();

    config.job_queue.job_transition_delay = AN_HOUR.as_secs_f64().try_into().unwrap();
    config
}

fn warming_between_jobs() -> Config {
    let mut config = automatic();

    WARMING.clone_into(&mut config.job_queue.job_transition_gcode);
    config
}

fn loading_on_startup() -> Config {
    let mut config = automatic();

    config.job_queue.load_on_startup = true;
    config.files.queue_gcode_uploads = true;
    config
}

fn eager() -> Limits {
    Limits {
        load_after_startup: Duration::from_millis(1),
        ..attentive()
    }
}

struct Listener {
    client: Client,
    changes: VecDeque<Value>,
    lines: Vec<String>,
}

impl Listener {
    async fn at(printer: &Printer) -> Self {
        Self {
            client: printer.connect().await,
            changes: VecDeque::new(),
            lines: Vec::new(),
        }
    }

    async fn next_change(&mut self) -> Value {
        if let Some(change) = self.changes.pop_front() {
            return change;
        }

        loop {
            let mut message = self.client.receive().await;

            self.take(&mut message);

            if let Some(change) = self.changes.pop_front() {
                return change;
            }
        }
    }

    fn take(&mut self, message: &mut Value) {
        if message["method"] == "notify_job_queue_changed" {
            self.changes.push_back(message["params"][0].take());
        } else if message["method"] == "notify_gcode_response" {
            self.lines
                .push(message["params"][0].as_str().unwrap().to_owned());
        }
    }

    async fn hears_state(&mut self, state: &str) {
        while self.next_change().await["queue_state"] != state {}
    }

    async fn hears_why(&mut self, why: &str) {
        let line = format!("// Job queue paused: {why}");

        while !self.lines.contains(&line) {
            let mut message = self.client.receive().await;

            self.take(&mut message);
        }
    }

    async fn ask(&mut self, method: &str, params: Value) -> Value {
        let id = self.client.send(method, params).await;

        loop {
            let mut message = self.client.receive().await;

            if message["id"] == id {
                return message;
            }

            self.take(&mut message);
        }
    }
}

struct Queued {
    printer: Printer,
    listener: Listener,
    computer: Computer,
}

impl Queued {
    async fn with(config: Config) -> Self {
        let computer = Computer::that_sees_klipper();
        let printer =
            Printer::start_beside_klipper_configured(computer.host(), eager(), config).await;

        for (name, reach) in [("a", 100), ("b", 120), ("c", 140), ("d", 160)] {
            printer.put(
                &format!("gcodes/{name}.gcode"),
                format!("G28\nG1 X{reach} F300\nG1 X0\nG1 X{reach}\nG1 X0\n"),
            );
        }

        Self {
            listener: Listener::at(&printer).await,
            printer,
            computer,
        }
    }

    async fn restarted(self, config: Config) -> Self {
        let Self {
            printer,
            listener,
            computer,
        } = self;

        drop(listener);

        let printer = printer
            .started_anew_configured(computer.host(), eager(), config)
            .await;

        Self {
            listener: Listener::at(&printer).await,
            printer,
            computer,
        }
    }

    async fn history(&self, ended: usize) -> Vec<Value> {
        let has_ended = async {
            loop {
                let list = self.printer.get("/server/history/list?order=asc").await;
                let mut reply = list.json();

                let jobs = reply["result"]["jobs"].as_array_mut().unwrap();

                if jobs.len() == ended && jobs[ended - 1]["status"] == "completed" {
                    return mem::take(jobs);
                }

                sleep(Duration::from_millis(5)).await;
            }
        };

        timeout(PATIENCE, has_ended).await.unwrap()
    }

    async fn behind_a_print(config: Config) -> Self {
        let mut queued = Self::with(config).await;

        queued.printer.starts_to_print("a.gcode").await;
        queued.post(&["b.gcode", "c.gcode"]).await;
        queued.listener.hears_state("ready").await;
        queued
    }

    async fn loading(config: Config) -> Self {
        let mut queued = Box::pin(Self::behind_a_print(config)).await;

        queued.finish_the_print();
        queued.listener.hears_state("loading").await;
        queued
    }

    async fn warming() -> Self {
        let queued = Self::loading(warming_between_jobs()).await;

        queued.klipper_has(2).await;

        assert_eq!(queued.scripts()[1], WARMING);

        queued
    }

    async fn post(&self, names: &[&str]) -> Value {
        let reply = self
            .printer
            .json(
                "POST /server/job_queue/job",
                json!({"filenames": names, "reset": false}),
            )
            .await;

        assert_eq!(reply.status, 200);

        reply.json()["result"].take()
    }

    async fn token_of(&self, name: &str) -> String {
        let asked = json!({"username": name, "password": "correct horse"});
        let created = self.printer.json("POST /access/user", asked).await;

        created.json()["result"]["token"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    async fn post_as(&self, token: &str, name: &str) {
        let line = format!("POST /server/job_queue/job?filenames={name}");
        let signed_in = format!("Bearer {token}");

        let reply = self
            .printer
            .http(&line, &[("authorization", &signed_in)], b"")
            .await;

        assert_eq!(reply.status, 200);
    }

    async fn press(&self, line: &str) -> Value {
        let reply = self.printer.json(line, json!({})).await;

        assert_eq!(reply.status, 200, "{line}");

        reply.json()["result"].take()
    }

    async fn a_macro_calls(&mut self, method: &str, until: &str) {
        let script = format!("CALL_REMOTE_METHOD METHOD={method}");

        self.listener
            .client
            .send("printer.gcode.script", json!({"script": script}))
            .await;

        let is_done = async {
            let done = self.listener.hears_state(until);

            tokio::pin!(done);

            while timeout(Duration::from_millis(5), &mut done).await.is_err() {
                self.printer.klipper().advance(A_MOMENT / 10).unwrap();
            }
        };

        timeout(PATIENCE, is_done).await.unwrap();
    }

    async fn status(&self) -> Value {
        self.printer.get("/server/job_queue/status").await.json()["result"].take()
    }

    async fn people(&self) -> Value {
        self.printer.get("/tiller/queue/people").await.json()["result"].take()
    }

    async fn press_with(&self, line: &str, asked: Value) {
        let reply = self.printer.json(line, asked).await;

        assert_eq!(reply.status, 200);
    }

    async fn id_of(&self, place: usize) -> String {
        self.status().await["queued_jobs"][place]["job_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    async fn names(&self) -> Vec<String> {
        names_in(&self.status().await)
    }

    fn scripts(&self) -> Vec<String> {
        self.printer.klipper().scripts()
    }

    async fn klipper_has(&self, scripts: usize) {
        let arrived = self
            .printer
            .klipper()
            .until(|klipper| klipper.scripts().len() >= scripts);

        timeout(PATIENCE, arrived).await.unwrap();
    }

    fn finish_the_print(&self) {
        let is_over = self
            .printer
            .klipper()
            .advance_until(AN_HOUR, |status| state_in(status) == "complete")
            .unwrap();

        assert!(is_over);

        self.printer.klipper().advance(A_MOMENT).unwrap();
    }

    async fn waits_with(&mut self, names: &[&str], why: &str) {
        let scripts = self.scripts();

        self.listener.hears_state("paused").await;
        self.listener.hears_why(why).await;

        let status = self.status().await;

        assert_eq!(status["queue_state"], "paused", "{why}");
        assert_eq!(names_in(&status), names, "{why}");
        assert_eq!(starts_in(&self.scripts()), starts_in(&scripts), "{why}");
        assert_eq!(self.printer.app.print().current(), None, "{why}");
    }
}

fn names_in(status: &Value) -> Vec<String> {
    status["queued_jobs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|job| job["filename"].as_str().unwrap().to_owned())
        .collect()
}

fn kept_of(status: &Value) -> Vec<[&Value; 3]> {
    status["queued_jobs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|job| [&job["filename"], &job["job_id"], &job["time_added"]])
        .collect()
}

fn starts_in(scripts: &[String]) -> Vec<&String> {
    scripts
        .iter()
        .filter(|script| script.starts_with("SDCARD_PRINT_FILE"))
        .collect()
}

fn state_in(status: &StatusTree) -> String {
    status
        .raw(PRINT_STATS)
        .and_then(|stats| stats["state"].as_str())
        .unwrap_or_default()
        .to_owned()
}

fn printing(name: &str) -> String {
    format!("SDCARD_PRINT_FILE FILENAME=\"{name}\"")
}

#[tokio::test]
async fn three_queued_files_print_one_after_another() {
    let mut queued = Queued::with(automatic()).await;

    let posted = queued.post(&["a.gcode", "b.gcode", "c.gcode"]).await;

    assert_eq!(posted["queue_state"], "paused");
    assert_eq!(
        queued.press("POST /server/job_queue/start").await["queue_state"],
        "loading"
    );

    for (count, left) in [(1, 2), (2, 1), (3, 0)] {
        queued.klipper_has(count).await;

        let loaded = loop {
            let change = queued.listener.next_change().await;

            if change["action"] == "job_loaded" {
                break change;
            }
        };

        assert_eq!(loaded["updated_queue"].as_array().unwrap().len(), left);
        assert_eq!(
            loaded["queue_state"],
            if left > 0 { "ready" } else { "paused" }
        );

        queued.printer.klipper().advance(A_MOMENT).unwrap();
        queued.printer.sees_job(JobState::Printing).await;
        queued.finish_the_print();
    }

    queued.printer.sees_job(JobState::Complete).await;

    assert_eq!(
        queued.scripts(),
        ["a.gcode", "b.gcode", "c.gcode"].map(printing)
    );

    let history = queued.history(3).await;

    for (job, name) in history.iter().zip(["a.gcode", "b.gcode", "c.gcode"]) {
        assert_eq!(job["filename"], name);
        assert_eq!(job["user"], "_TRUSTED_USER_");
    }
}

#[tokio::test]
async fn the_endpoints_answer_as_documented_over_both_transports() {
    let mut queued = Queued::with(Config::default()).await;

    let over_http = queued
        .printer
        .http(
            "POST /server/job_queue/job?filenames=a.gcode,/b.gcode",
            &[],
            b"",
        )
        .await
        .json()["result"]
        .take();
    let added = queued.listener.next_change().await;

    let mut fields = over_http["queued_jobs"][0]
        .as_object()
        .unwrap()
        .keys()
        .collect::<Vec<_>>();

    fields.sort();

    assert_eq!(
        fields,
        ["filename", "job_id", "time_added", "time_in_queue"]
    );
    assert_eq!(names_in(&over_http), ["a.gcode", "b.gcode"]);
    assert_eq!(over_http["queue_state"], "paused");
    assert_eq!(added["action"], "jobs_added");
    assert_eq!(added["queue_state"], "paused");
    assert_eq!(added["updated_queue"].as_array().unwrap().len(), 2);

    let id = queued.id_of(1).await;
    let ask = async |queued: &mut Queued, method: &str, params: Value| {
        queued
            .listener
            .ask(&format!("server.job_queue.{method}"), params)
            .await
    };

    let jumped = ask(&mut queued, "jump", json!({"job_id": id})).await;
    let moved = queued.listener.next_change().await;

    assert_eq!(names_in(&jumped["result"]), ["b.gcode", "a.gcode"]);
    assert_eq!(moved["action"], "state_changed");
    assert_eq!(moved["updated_queue"][0]["job_id"], id);

    let unknown = ask(&mut queued, "jump", json!({"job_id": "nobody"})).await;
    let missing = ask(
        &mut queued,
        "post_job",
        json!({"filenames": ["c.gcode", "gone.gcode"]}),
    )
    .await;
    let unnamed = ask(&mut queued, "delete_job", json!({})).await;

    assert_eq!(
        unknown["error"],
        json!({"code": 400, "message": "Invalid job id: nobody"})
    );
    assert_eq!(
        missing["error"],
        json!({"code": 400, "message": "G-Code File gone.gcode does not exist"})
    );
    assert_eq!(
        unnamed["error"],
        json!({"code": 400, "message": "No data for argument: job_ids"})
    );

    let left = queued
        .printer
        .http(
            &format!("DELETE /server/job_queue/job?job_ids={id},nobody"),
            &[],
            b"",
        )
        .await
        .json();
    let removed = queued.listener.next_change().await;

    assert_eq!(names_in(&left["result"]), ["a.gcode"]);
    assert_eq!(removed["action"], "jobs_removed");

    let reset = ask(
        &mut queued,
        "post_job",
        json!({"filenames": ["c.gcode"], "reset": true}),
    )
    .await;
    let status = ask(&mut queued, "status", json!({})).await;
    let paused = ask(&mut queued, "pause", json!({})).await;
    let emptied = ask(&mut queued, "delete_job", json!({"all": true})).await;
    let started = ask(&mut queued, "start", json!({})).await;
    let info = queued.printer.get("/server/info").await.json();

    for reply in [&reset, &status, &paused] {
        assert_eq!(names_in(&reply["result"]), ["c.gcode"]);
    }

    assert_eq!(
        emptied["result"],
        json!({"queued_jobs": [], "queue_state": "paused"})
    );
    assert_eq!(started["result"], emptied["result"]);
    assert!(
        info["result"]["components"]
            .as_array()
            .unwrap()
            .contains(&json!("job_queue"))
    );
}

#[tokio::test]
async fn the_next_job_waits_for_a_person_unless_transitions_are_automatic() {
    let mut queued = Queued::with(Config::default()).await;

    queued.printer.starts_to_print("a.gcode").await;
    queued.post(&["b.gcode", "c.gcode"]).await;
    queued.finish_the_print();
    queued.printer.sees_job(JobState::Complete).await;

    assert_eq!(queued.status().await["queue_state"], "paused");
    assert_eq!(queued.scripts().len(), 1);

    queued.press("POST /server/job_queue/start").await;
    queued.klipper_has(2).await;
    queued.listener.hears_state("starting").await;
    queued.listener.hears_state("paused").await;

    assert_eq!(queued.scripts()[1], printing("b.gcode"));
    assert_eq!(queued.names().await, ["c.gcode"]);
}

#[tokio::test]
async fn a_print_that_was_cancelled_is_not_followed_by_the_next() {
    for method in ["printer.print.cancel", "printer.gcode.script"] {
        let mut queued = Queued::behind_a_print(automatic()).await;
        let why = if method == "printer.print.cancel" {
            "the print was to be cancelled"
        } else {
            "a.gcode was cancelled"
        };

        queued
            .listener
            .client
            .send(method, json!({"script": "CANCEL_PRINT"}))
            .await;
        timeout(PATIENCE, async {
            while state_in(&queued.printer.klipper().status()) != "cancelled" {
                sleep(Duration::from_millis(1)).await;
                queued.printer.klipper().advance(A_MOMENT / 10).unwrap();
            }
        })
        .await
        .unwrap();
        queued.printer.klipper().advance(A_MOMENT).unwrap();

        queued.printer.sees_job(JobState::Cancelled).await;
        queued.waits_with(&["b.gcode", "c.gcode"], why).await;
    }
}

#[tokio::test]
async fn a_print_that_failed_is_not_followed_by_the_next() {
    let mut queued = Queued::with(automatic()).await;

    queued
        .printer
        .put("gcodes/fails.gcode", "G28\nG1 X50 F300\nG1 X9000\n");
    queued.printer.starts_to_print("fails.gcode").await;
    queued.post(&["b.gcode"]).await;
    queued.listener.hears_state("ready").await;
    queued.printer.klipper().advance(AN_HOUR).unwrap();
    queued.printer.sees_job(JobState::Error).await;

    queued
        .waits_with(&["b.gcode"], "fails.gcode ended with an error")
        .await;
}

#[tokio::test]
async fn a_print_ended_by_a_shutdown_or_a_stop_is_not_followed_by_the_next() {
    for is_a_stop in [true, false] {
        let mut queued = Queued::behind_a_print(automatic()).await;

        let why = if is_a_stop {
            queued.press("POST /printer/emergency_stop").await;
            "the emergency stop was pressed"
        } else {
            queued.printer.klipper().shut_down("Lost MCU").unwrap();
            "Klipper shut down"
        };

        queued.printer.klipper().advance(A_MOMENT).unwrap();
        queued.printer.reaches(KlippyState::Shutdown).await;
        queued.waits_with(&["b.gcode", "c.gcode"], why).await;
    }
}

#[tokio::test]
async fn a_print_that_completes_after_the_link_was_lost_is_not_followed_by_the_next() {
    for completes_unseen in [true, false] {
        let mut queued = Queued::behind_a_print(automatic()).await;

        queued.printer.cut_the_link().await;

        if completes_unseen {
            queued.finish_the_print();
        }

        queued.printer.mend_the_link();
        queued.printer.reaches(KlippyState::Ready).await;

        if !completes_unseen {
            queued.printer.sees_job(JobState::Printing).await;
            queued.finish_the_print();
        }

        queued.printer.sees_job(JobState::Complete).await;
        queued
            .waits_with(&["b.gcode", "c.gcode"], "the link to Klipper was lost")
            .await;
    }
}

#[tokio::test]
async fn a_klipper_that_starts_again_starts_nothing_that_was_queued_before() {
    let mut queued = Queued::behind_a_print(loading_on_startup()).await;

    queued.printer.klipper().vanish().unwrap();
    queued.printer.reaches(KlippyState::Disconnected).await;
    queued.computer.loses_klipper();
    queued.printer.klipper().come_back(Arrival::Ready).unwrap();
    queued.printer.reaches(KlippyState::Ready).await;
    queued.printer.sees_job(JobState::Standby).await;

    queued
        .waits_with(&["b.gcode", "c.gcode"], "the link to Klipper was lost")
        .await;
}

#[tokio::test]
async fn a_queue_outlives_a_restart_in_its_order_and_starts_nothing_before_a_person_does() {
    let queued = Queued::with(loading_on_startup()).await;

    let ada = queued.token_of("ada").await;

    queued.post_as(&ada, "c.gcode").await;
    queued.post(&["a.gcode", "b.gcode"]).await;

    let last = queued.id_of(2).await;

    queued
        .press(&format!("POST /server/job_queue/jump?job_id={last}"))
        .await;

    let before = queued.status().await;
    let mut queued = queued.restarted(loading_on_startup()).await;

    queued.printer.says_in_the_console(STARTED_AGAIN).await;

    let after = queued.status().await;

    assert_eq!(names_in(&before), ["b.gcode", "c.gcode", "a.gcode"]);
    assert_eq!(kept_of(&after), kept_of(&before));
    assert_eq!(after["queue_state"], "paused");

    queued.printer.klipper().vanish().unwrap();
    queued.printer.reaches(KlippyState::Disconnected).await;
    queued.printer.klipper().come_back(Arrival::Ready).unwrap();
    queued.printer.sees_job(JobState::Standby).await;
    queued.printer.starts_to_print("d.gcode").await;
    queued.finish_the_print();
    queued.printer.sees_job(JobState::Complete).await;

    assert_eq!(
        queued.press("POST /server/job_queue/start").await["queue_state"],
        "loading"
    );

    queued.klipper_has(2).await;
    queued.listener.hears_state("ready").await;
    queued.printer.klipper().advance(A_MOMENT).unwrap();
    queued.printer.sees_job(JobState::Printing).await;
    queued.finish_the_print();
    queued.klipper_has(3).await;
    queued.printer.klipper().advance(A_MOMENT).unwrap();
    queued.printer.sees_job(JobState::Printing).await;
    queued.finish_the_print();

    assert_eq!(
        queued.scripts(),
        ["d.gcode", "b.gcode", "c.gcode"].map(printing)
    );

    let jobs = queued.history(3).await;

    assert_eq!(jobs[1]["user"], "_TRUSTED_USER_");
    assert_eq!(jobs[2]["user"], "ada");
}

#[tokio::test]
async fn a_restart_during_a_print_leaves_what_comes_after_it_to_a_person() {
    let queued = Queued::behind_a_print(loading_on_startup()).await;
    let queued = queued.restarted(loading_on_startup()).await;

    queued.printer.says_in_the_console(STARTED_AGAIN).await;
    queued.post(&["d.gcode"]).await;
    queued.finish_the_print();
    queued.printer.sees_job(JobState::Complete).await;
    queued.history(1).await;

    let status = queued.status().await;

    assert_eq!(names_in(&status), ["b.gcode", "c.gcode", "d.gcode"]);
    assert_eq!(status["queue_state"], "paused");
    assert_eq!(queued.scripts(), [printing("a.gcode")]);
}

#[tokio::test]
async fn a_job_already_handed_to_klipper_does_not_come_back_after_a_crash_or_a_restart() {
    let queued = Queued::with(automatic()).await;

    queued.post(&["b.gcode", "c.gcode"]).await;

    let _warming = queued.printer.klipper_gets_past_us(WARMING).await;

    queued.klipper_has(1).await;
    queued.press("POST /server/job_queue/start").await;
    queued.klipper_has(2).await;

    let after_a_crash = queued.printer.job_queue_after_a_crash_now().await;

    assert_eq!(queued.names().await, ["b.gcode", "c.gcode"]);
    assert_eq!(after_a_crash.len(), 1);
    assert_eq!(after_a_crash[0].file, "c.gcode");

    let queued = queued.restarted(automatic()).await;

    queued.printer.says_in_the_console(STARTED_AGAIN).await;

    assert_eq!(queued.names().await, ["c.gcode"]);

    queued.printer.klipper().advance(AN_HOUR).unwrap();
    queued.printer.sees_job(JobState::Complete).await;
    queued.history(1).await;

    assert_eq!(queued.names().await, ["c.gcode"]);
    assert_eq!(starts_in(&queued.scripts()), [&printing("b.gcode")]);
}

#[tokio::test]
async fn a_job_whose_start_was_lost_with_the_link_is_not_queued_any_more() {
    let mut queued = Queued::with(automatic()).await;

    queued.post(&["b.gcode", "c.gcode"]).await;

    let _warming = queued.printer.klipper_gets_past_us(WARMING).await;

    queued.klipper_has(1).await;
    queued.press("POST /server/job_queue/start").await;
    queued.klipper_has(2).await;
    queued.printer.cut_the_link().await;

    while queued.listener.next_change().await["action"] != "job_loaded" {}

    queued
        .listener
        .hears_why("the link to Klipper was lost")
        .await;

    let status = queued.status().await;

    assert_eq!(names_in(&status), ["c.gcode"]);
    assert_eq!(status["queue_state"], "paused");
}

async fn can_be_called_off_in_every_way(config: Config) {
    let interruptions = [
        ("POST /server/job_queue/pause", None),
        (
            "DELETE /server/job_queue/job?job_ids=",
            Some("the job to be started was deleted"),
        ),
        (
            "POST /printer/print/cancel",
            Some("the print was to be cancelled"),
        ),
        (
            "POST /printer/print/pause",
            Some("the printer was to be paused"),
        ),
        (
            "POST /printer/emergency_stop",
            Some("the emergency stop was pressed"),
        ),
    ];

    for (line, why) in interruptions {
        let mut queued = Queued::loading(config.clone()).await;
        let is_warming = !config.job_queue.job_transition_gcode.is_empty();

        if is_warming {
            queued.klipper_has(2).await;
        }

        let is_a_deletion = line.starts_with("DELETE");
        let line = if is_a_deletion {
            format!("{line}{}", queued.id_of(0).await)
        } else {
            line.to_owned()
        };

        let kind = [("content-type", "application/json")];
        let pressed = queued.printer.http(&line, &kind, b"{}");
        let advanced = async {
            queued.listener.hears_state("paused").await;
            queued.printer.klipper().advance(AN_HOUR).unwrap();
            sleep(Duration::from_millis(1)).await;
            queued.printer.klipper().advance(AN_HOUR).unwrap();
        };

        let (reply, ()) = tokio::join!(pressed, advanced);

        assert_eq!(reply.status, 200, "{line}");

        if let Some(why) = why {
            queued.listener.hears_why(why).await;
        }

        let left: &[&str] = if is_a_deletion {
            &["c.gcode"]
        } else {
            &["b.gcode", "c.gcode"]
        };

        assert_eq!(queued.names().await, left, "{line}");
        assert_eq!(queued.status().await["queue_state"], "paused", "{line}");
        assert_eq!(
            starts_in(&queued.scripts()),
            [&printing("a.gcode")],
            "{line}"
        );
    }
}

#[tokio::test]
async fn the_wait_between_two_jobs_can_be_called_off_in_every_way() {
    Box::pin(can_be_called_off_in_every_way(
        waiting_an_hour_between_jobs(),
    ))
    .await;
}

#[tokio::test]
async fn the_gcode_between_two_jobs_can_be_called_off_in_every_way() {
    Box::pin(can_be_called_off_in_every_way(warming_between_jobs())).await;
}

#[tokio::test]
async fn a_print_somebody_else_begins_between_two_jobs_calls_the_next_one_off() {
    for (config, scripts_with_the_other) in [
        (waiting_an_hour_between_jobs(), 2),
        (warming_between_jobs(), 3),
    ] {
        let mut queued = Queued::loading(config).await;

        queued.klipper_has(scripts_with_the_other - 1).await;
        queued
            .listener
            .client
            .send("printer.print.start", json!({"filename": "d.gcode"}))
            .await;
        queued.klipper_has(scripts_with_the_other).await;

        let has_begun = queued
            .printer
            .klipper()
            .advance_until(AN_HOUR, |status| state_in(status) == "printing")
            .unwrap();

        assert!(has_begun);

        queued.printer.klipper().advance(A_MOMENT).unwrap();
        queued.listener.hears_state("paused").await;

        assert_eq!(queued.names().await, ["b.gcode", "c.gcode"]);

        queued.finish_the_print();
        queued.printer.sees_job(JobState::Complete).await;

        assert_eq!(queued.status().await["queue_state"], "paused");
        assert_eq!(
            starts_in(&queued.scripts()),
            [&printing("a.gcode"), &printing("d.gcode")]
        );
    }
}

#[tokio::test]
async fn a_link_lost_between_two_jobs_calls_the_next_one_off() {
    for config in [waiting_an_hour_between_jobs(), warming_between_jobs()] {
        let mut queued = Queued::loading(config).await;

        queued.printer.cut_the_link().await;
        queued.printer.mend_the_link();
        queued.printer.reaches(KlippyState::Ready).await;
        queued.printer.klipper().advance(AN_HOUR).unwrap();

        queued
            .waits_with(&["b.gcode", "c.gcode"], "the link to Klipper was lost")
            .await;
    }
}

#[tokio::test]
async fn the_transition_gcode_is_over_before_the_next_job_starts() {
    let mut queued = Queued::warming().await;

    assert_eq!(queued.status().await["queue_state"], "loading");

    queued.printer.klipper().advance(AN_HOUR).unwrap();
    queued.klipper_has(3).await;
    queued.listener.hears_state("starting").await;

    assert_eq!(queued.scripts()[2], printing("b.gcode"));
}

#[tokio::test]
async fn a_transition_gcode_that_fails_or_pauses_the_printer_keeps_the_next_job_back() {
    for (gcode, why) in [
        (
            "G1 X9000",
            "job_transition_gcode failed: Move out of range: 9000.000 0.000 0.000 [0.000]",
        ),
        ("PAUSE", "b.gcode was not started: the printer is paused"),
    ] {
        let mut config = automatic();

        gcode.clone_into(&mut config.job_queue.job_transition_gcode);

        let mut queued = Queued::loading(config).await;

        queued.klipper_has(2).await;
        queued.printer.klipper().advance(A_MOMENT).unwrap();
        queued.waits_with(&["b.gcode", "c.gcode"], why).await;
    }
}

#[tokio::test]
async fn a_queued_file_is_started_only_as_it_was_when_it_was_queued() {
    let gone = "b.gcode was not started: it was moved or deleted after it was queued";
    let replaced = "b.gcode was not started: it was replaced after it was queued";

    for (line, why) in [
        ("DELETE /server/files/gcodes/b.gcode", gone),
        ("POST /server/files/move", gone),
        ("POST /server/files/upload", replaced),
    ] {
        let mut queued = Queued::behind_a_print(automatic()).await;

        let status = if line.ends_with("upload") {
            let another = Form::default().file("b.gcode", "G28\nG1 X50 F300\n");

            queued.printer.upload(&another).await.status
        } else {
            let away = json!({"source": "gcodes/b.gcode", "dest": "gcodes/later.gcode"});

            queued.printer.json(line, away).await.status
        };

        assert!([200, 201].contains(&status), "{line}");

        queued.finish_the_print();
        queued.printer.sees_job(JobState::Complete).await;
        queued.waits_with(&["b.gcode", "c.gcode"], why).await;
    }
}

#[tokio::test]
async fn a_job_moved_to_the_front_during_the_wait_is_the_next() {
    let mut queued = Queued::warming().await;

    let id = queued.id_of(1).await;

    queued
        .press(&format!("POST /server/job_queue/jump?job_id={id}"))
        .await;
    queued.printer.klipper().advance(AN_HOUR).unwrap();
    queued.klipper_has(3).await;
    queued.listener.hears_state("starting").await;

    assert_eq!(queued.scripts()[2], printing("c.gcode"));
}

#[tokio::test]
async fn uploads_that_cannot_be_printed_now_are_queued_if_the_owner_says_so() {
    let mut config = automatic();

    config.files.queue_gcode_uploads = true;

    let mut queued = Queued::with(config).await;
    let form = |name: &str| {
        Form::default()
            .field("print", "true")
            .file(name, "G28\nG1 X80 F300\nG1 X0\n")
    };
    let not_to_print = Form::default().file("kept.gcode", "G28\n");

    let first = queued.printer.upload(&form("first.gcode")).await.json();

    queued.printer.klipper().advance(A_MOMENT).unwrap();
    queued.printer.sees_job(JobState::Printing).await;

    let second = queued.printer.upload(&form("second.gcode")).await.json();
    let kept = queued.printer.upload(&not_to_print).await.json();
    let no_gcode = queued.printer.upload(&form("notes.txt")).await.json();
    let fate = |uploaded: &Value| {
        ["print_started", "print_queued"].map(|field| uploaded[field].as_bool().unwrap())
    };

    assert_eq!(fate(&first), [true, false]);
    assert_eq!(fate(&second), [false, true]);
    assert_eq!(fate(&kept), [false, false]);
    assert_eq!(fate(&no_gcode), [false, false]);
    assert_eq!(queued.names().await, ["second.gcode"]);

    queued.listener.hears_state("ready").await;
    queued.finish_the_print();
    queued.klipper_has(2).await;

    assert_eq!(queued.scripts()[1], printing("second.gcode"));
}

#[tokio::test]
async fn an_upload_whose_start_was_lost_with_the_link_is_not_queued_as_well() {
    let mut config = automatic();

    config.files.queue_gcode_uploads = true;

    let mut queued = Queued::with(config).await;
    let form = Form::default()
        .field("print", "true")
        .file("e.gcode", "G28\n");

    queued
        .listener
        .client
        .send("printer.gcode.script", json!({"script": WARMING}))
        .await;
    queued.klipper_has(1).await;

    let (uploaded, ()) = tokio::join!(queued.printer.upload(&form), async {
        queued.klipper_has(2).await;
        queued.printer.cut_the_link().await;
    });

    assert_eq!(uploaded.json()["print_queued"], false);
    assert_eq!(queued.names().await, Vec::<String>::new());
}

#[tokio::test]
async fn what_is_queued_while_klipper_is_away_starts_with_it_if_the_owner_says_so() {
    let mut queued = Queued::with(loading_on_startup()).await;

    queued.printer.klipper().vanish().unwrap();
    queued.printer.reaches(KlippyState::Disconnected).await;

    let form = Form::default()
        .field("print", "true")
        .file("e.gcode", "G28\n");
    let uploaded = queued.printer.upload(&form).await.json();

    assert_eq!(uploaded["print_queued"], true);

    queued
        .printer
        .klipper()
        .come_back(Arrival::Starting)
        .unwrap();
    queued.printer.reaches(KlippyState::Startup).await;

    assert_eq!(queued.status().await["queue_state"], "paused");

    queued.printer.klipper().finish_startup().unwrap();
    queued.printer.klipper().advance(A_MOMENT).unwrap();
    queued.klipper_has(1).await;
    queued.listener.hears_state("starting").await;

    assert_eq!(queued.scripts(), [printing("e.gcode")]);
}

#[tokio::test]
async fn more_jobs_than_the_queue_holds_are_refused() {
    let limits = Limits {
        queued_jobs: 2,
        ..Limits::default()
    };
    let printer =
        Printer::start_beside_klipper_configured(no_computer(), limits, Config::default()).await;

    printer.put("gcodes/a.gcode", "G28\n");

    let refused = printer
        .http(
            "POST /server/job_queue/job?filenames=a.gcode,a.gcode,a.gcode",
            &[],
            b"",
        )
        .await;

    assert_eq!(
        (refused.status, refused.message()),
        (400, "the job queue holds at most 2 jobs".to_owned())
    );
}

#[tokio::test]
async fn macros_pause_the_queue_and_start_it() {
    let mut queued = Queued::with(automatic()).await;

    queued.printer.put(
        "gcodes/restless.gcode",
        format!("G28\n{}", "G1 X1 F300\nG1 X0\n".repeat(2000)),
    );
    queued.printer.starts_to_print("restless.gcode").await;
    queued.post(&["b.gcode"]).await;
    queued.listener.hears_state("ready").await;
    queued.a_macro_calls("pause_job_queue", "paused").await;
    queued.a_macro_calls("start_job_queue", "ready").await;
    queued.a_macro_calls("pause_job_queue", "paused").await;
    queued.finish_the_print();
    queued.printer.sees_job(JobState::Complete).await;

    assert_eq!(starts_in(&queued.scripts()), [&printing("restless.gcode")]);

    queued.a_macro_calls("start_job_queue", "starting").await;
    queued.listener.hears_state("paused").await;

    assert_eq!(
        starts_in(&queued.scripts()),
        [&printing("restless.gcode"), &printing("b.gcode")]
    );
}

#[tokio::test]
async fn an_order_is_told_to_everybody_survives_a_restart_and_is_not_forced_on_a_changed_queue() {
    let mut queued = Queued::with(automatic()).await;

    let ada = queued.token_of("ada").await;

    queued.post(&["a.gcode", "b.gcode"]).await;
    queued.post_as(&ada, "c.gcode").await;

    let before = queued.status().await;
    let ids = kept_of(&before)
        .iter()
        .map(|job| job[1])
        .collect::<Vec<_>>();
    let order = json!({"seen": ids, "wanted": [ids[2], ids[0], ids[1]]});

    let ordered = queued
        .listener
        .ask("tiller.queue.order", order.clone())
        .await;
    let told = loop {
        let change = queued.listener.next_change().await;

        if change["action"] == "state_changed" {
            break change;
        }
    };
    let again = queued.printer.json("POST /tiller/queue/order", order).await;
    let refused = again.json()["error"].take();

    assert_eq!(
        names_in(&ordered["result"]),
        ["c.gcode", "a.gcode", "b.gcode"]
    );
    assert_eq!(told["updated_queue"][0]["job_id"], *ids[2]);
    assert_eq!(told["queue_state"], "paused");
    assert_eq!(again.status, 409);
    assert_eq!(names_in(&refused["data"]), names_in(&ordered["result"]));
    assert_eq!(queued.scripts(), [""; 0]);

    let queued = queued.restarted(automatic()).await;
    let after = queued.status().await;

    assert_eq!(kept_of(&after), kept_of(&ordered["result"]));

    queued.press("POST /server/job_queue/start").await;
    queued.klipper_has(1).await;

    assert_eq!(queued.scripts(), [printing("c.gcode")]);

    queued.printer.klipper().advance(A_MOMENT).unwrap();
    queued.printer.sees_job(JobState::Printing).await;
    queued.finish_the_print();

    assert_eq!(queued.history(1).await[0]["user"], "ada");
}

#[tokio::test]
async fn whoever_queued_a_job_is_named_also_after_a_new_order_and_a_restart() {
    let queued = Queued::with(Config::default()).await;

    let ada = queued.token_of("ada").await;
    let bob = queued.token_of("bob").await;

    queued.post_as(&ada, "a.gcode").await;
    queued.post_as(&bob, "b.gcode").await;
    queued.post(&["c.gcode"]).await;

    let first = queued.id_of(0).await;
    let second = queued.id_of(1).await;
    let third = queued.id_of(2).await;

    let named = json!({"people": {first.as_str(): "ada", second.as_str(): "bob"}});
    let order = json!({"seen": [first, second, third], "wanted": [third, second, first]});

    assert_eq!(queued.people().await, named);

    queued.press_with("POST /tiller/queue/order", order).await;

    assert_eq!(queued.people().await, named);

    let mut queued = queued.restarted(Config::default()).await;

    let told = queued.listener.ask("tiller.queue.people", json!({})).await;
    let status = queued.status().await;
    let shape: BTreeSet<_> = status["queued_jobs"][1]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();

    assert_eq!(told["result"], named);
    assert_eq!(
        shape,
        BTreeSet::from(["filename", "job_id", "time_added", "time_in_queue"])
    );
}
