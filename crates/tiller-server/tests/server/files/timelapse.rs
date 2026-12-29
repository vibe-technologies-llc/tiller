use std::{
    collections::{BTreeSet, VecDeque},
    env, fs,
    path::Path,
    process::Command,
    time::Duration,
};

use serde_json::{Map, Value, json};
use tempfile::TempDir;
use tiller_camera::Priority;
use tiller_config::Config;
use tiller_machine::{Kernel, Machine, Moment, NoServiceManager};
use tiller_macros::TIMELAPSE;
use tiller_protocol::{
    KlippyState,
    objects::{JobState, PRINT_STATS},
};
use tiller_server::{Host, Limits};
use tiller_sim::Arrival;
use tokio::time::{sleep, timeout};

use crate::{
    ffmpeg::install_ffmpeg,
    files::printer::{Client, PATIENCE, Printer, no_computer},
};

mod encoders;

const EVENT: &str = "notify_timelapse_event";
const GET_SETTINGS: &str = "machine.timelapse.get_settings";
const POST_SETTINGS: &str = "machine.timelapse.post_settings";
const RENDER: &str = "machine.timelapse.render";
const SAVE_FRAMES: &str = "machine.timelapse.saveframes";
const LAST_FRAME: &str = "machine.timelapse.lastframeinfo";
const STATUS: &str = "tiller.timelapse.status";

const LAYERS: u32 = 3;
const LONGEST_PRINT: Duration = Duration::from_hours(1);
const FILE: &str = "plates/tower.gcode";

fn limits() -> Limits {
    let mut limits = Limits::default();

    limits.cameras.settling = Duration::ZERO;
    limits.cameras.linger = Duration::from_millis(50);
    limits.save_again_after = Duration::from_millis(20);
    limits.camera_picture = Duration::from_secs(2);
    limits.rest_before_a_render = Duration::from_millis(1);
    limits.look_for_a_print_beside_every = Duration::from_millis(20);
    limits
}

struct Filmed {
    printer: Printer,
    programs: TempDir,
    client: Client,
    heard: VecDeque<Value>,
}

impl Filmed {
    async fn start() -> Self {
        let programs = tempfile::tempdir().unwrap();

        install_ffmpeg(programs.path());

        Self::start_with(programs, limits()).await
    }

    async fn start_with(programs: TempDir, limits: Limits) -> Self {
        let config = config(programs.path());
        let host = a_computer(programs.path());

        let printer = Printer::start_beside_klipper_configured(host, limits, config).await;

        printer.put(&format!("gcodes/{FILE}"), gcode_with_layers());

        Self {
            client: printer.connect().await,
            heard: VecDeque::new(),
            printer,
            programs,
        }
    }

    async fn with_a_camera(self) -> Self {
        let mut filmed = self;

        let added = filmed
            .client
            .ask("tiller.cameras.add", json!({"source": "test_picture"}))
            .await;

        assert!(added["error"].is_null(), "{added}");
        filmed
    }

    async fn turned_on(settings: Value) -> Self {
        let mut filmed = Self::start().await.with_a_camera().await;

        filmed.changes(json!({"enabled": true})).await;
        filmed.changes(settings).await;
        filmed
    }

    async fn restarted_with(self, limits: Limits) -> Self {
        let Self {
            printer,
            programs,
            client,
            ..
        } = self;

        drop(client);

        let printer = printer
            .started_anew_configured(a_computer(programs.path()), limits, config(programs.path()))
            .await;

        printer.reaches(KlippyState::Ready).await;

        Self {
            client: printer.connect().await,
            heard: VecDeque::new(),
            printer,
            programs,
        }
    }

    async fn asks(&mut self, method: &str, params: Value) -> Value {
        let id = self.client.send(method, params).await;

        loop {
            let mut message = self.client.receive().await;

            if message["id"] == id {
                assert!(message["error"].is_null(), "{method}: {message}");

                return message["result"].take();
            }

            self.keep_if_it_is_an_event(message);
        }
    }

    fn keep_if_it_is_an_event(&mut self, mut message: Value) {
        if message["method"] == EVENT {
            self.heard.push_back(message["params"][0].take());
        }
    }

    async fn changes(&mut self, settings: Value) -> Value {
        self.asks(POST_SETTINGS, settings).await
    }

    async fn hears(&mut self, holds: impl Fn(&Value) -> bool) -> Value {
        let heard = async {
            loop {
                while let Some(event) = self.heard.pop_front() {
                    if holds(&event) {
                        return event;
                    }
                }

                let message = self.client.receive().await;

                self.keep_if_it_is_an_event(message);
            }
        };

        timeout(PATIENCE, heard).await.unwrap()
    }

    async fn hears_render(&mut self, status: &str) -> Value {
        self.hears(|event| event["action"] == "render" && event["status"] == status)
            .await
    }

    async fn hears_frame(&mut self) -> Value {
        self.hears(|event| event["action"] == "newframe").await
    }

    async fn status_that(&mut self, holds: impl Fn(&Value) -> bool) -> Value {
        let seen = async {
            loop {
                let status = self.asks(STATUS, json!({})).await;

                if holds(&status) {
                    return status;
                }

                sleep(Duration::from_millis(5)).await;
            }
        };

        timeout(PATIENCE, seen).await.unwrap()
    }

    async fn starts_to_print(&mut self) {
        self.asks("printer.print.start", json!({"filename": FILE}))
            .await;
    }

    fn reaches_layer(&self, layer: u32) {
        let reached = self
            .printer
            .klipper()
            .advance_until(LONGEST_PRINT, |status| {
                status
                    .raw(PRINT_STATS)
                    .is_some_and(|stats| stats["info"]["current_layer"] == layer)
            })
            .unwrap();

        assert!(reached);
    }

    async fn prints_layers(&mut self, layers: impl IntoIterator<Item = u32>) -> Vec<Value> {
        let mut frames = Vec::new();

        for layer in layers {
            self.reaches_layer(layer);
            frames.push(self.hears_frame().await);
        }

        frames
    }

    async fn ends_its_print(&self) {
        self.printer.klipper().advance(LONGEST_PRINT).unwrap();
        self.printer.sees_job(JobState::Complete).await;
    }

    async fn cancels_its_print(&mut self) {
        let id = self.client.send("printer.print.cancel", json!({})).await;

        loop {
            self.printer
                .klipper()
                .advance(Duration::from_secs(1))
                .unwrap();

            if let Ok(message) = timeout(Duration::from_millis(5), self.client.receive()).await {
                if message["id"] == id {
                    return;
                }

                self.keep_if_it_is_an_event(message);
            }
        }
    }

    async fn prints_it_all(&mut self) -> Vec<Value> {
        self.starts_to_print().await;

        let frames = self.prints_layers(1..=LAYERS).await;

        self.ends_its_print().await;
        frames
    }

    async fn has_macros(&self, contents: &str) {
        let klipper = self.printer.klipper();

        klipper.include(contents).unwrap();
        klipper.vanish().unwrap();
        self.printer.reaches(KlippyState::Disconnected).await;
        klipper.come_back(Arrival::Ready).unwrap();
        self.printer.reaches(KlippyState::Ready).await;
    }

    async fn klipper_runs(&self, words: &str) {
        let runs = self.printer.klipper().until(|klipper| {
            klipper
                .scripts()
                .iter()
                .any(|script| script.contains(words))
        });

        timeout(PATIENCE, runs).await.unwrap();
    }

    fn films(&self, does: &str, words: &str) {
        fs::write(self.programs.path().join(does), words).unwrap();
    }

    fn films_as_always(&self, no_longer: &str) {
        fs::remove_file(self.programs.path().join(no_longer)).unwrap();
    }

    async fn is_filming(&self, times: usize) -> u32 {
        let began = async {
            loop {
                let pids =
                    fs::read_to_string(self.programs.path().join("films")).unwrap_or_default();

                if pids.lines().count() == times {
                    return pids.lines().last().unwrap().parse().unwrap();
                }

                sleep(Duration::from_millis(5)).await;
            }
        };

        timeout(PATIENCE, began).await.unwrap()
    }

    fn started_cameras(&self) -> Vec<u32> {
        fs::read_to_string(self.programs.path().join("started"))
            .unwrap()
            .lines()
            .map(|pid| pid.parse().unwrap())
            .collect()
    }

    fn videos(&self) -> Vec<String> {
        self.printer.names("timelapse")
    }

    async fn frames_are_swept(&self) {
        let swept = async {
            while !self.printer.names("timelapse_frames").is_empty() {
                sleep(Duration::from_millis(5)).await;
            }
        };

        timeout(PATIENCE, swept).await.unwrap();
    }

    async fn wrote_late(&self) {
        let wrote = async {
            while !self.programs.path().join("wrote_late").exists() {
                sleep(Duration::from_millis(5)).await;
            }
        };

        timeout(PATIENCE, wrote).await.unwrap();
    }
}

struct Silent;

impl Kernel for Silent {}

fn a_computer(programs: &Path) -> Host {
    let root = programs.join("computer");

    if !root.exists() {
        return no_computer().without_the_usual_programs();
    }

    let start = Moment {
        unix: 0.0,
        since_start: Duration::ZERO,
    };
    let machine = Machine::new(root, Silent, NoServiceManager, Vec::new(), start);

    Host::new(machine)
        .with_programs_at(Priority::Inherited)
        .without_the_usual_programs()
}

fn config(programs: &Path) -> Config {
    let mut config = Config::default();

    config.cameras.programs = Some(programs.to_owned());
    config
}

fn gcode_with_layers() -> String {
    let layers = (1..=LAYERS)
        .map(|layer| {
            format!(
                "SET_PRINT_STATS_INFO TOTAL_LAYER={LAYERS} CURRENT_LAYER={layer}\n\
                 G1 X200 F300\nG1 X0\n"
            )
        })
        .collect::<Vec<_>>()
        .concat();

    format!("G28\n{layers}")
}

async fn is_gone(pid: u32) {
    let gone = async {
        while Path::new(&format!("/proc/{pid}/stdin")).exists()
            || fs::read_to_string(format!("/proc/{pid}/stat"))
                .is_ok_and(|stat| !stat.contains(") Z "))
        {
            sleep(Duration::from_millis(5)).await;
        }
    };

    timeout(PATIENCE, gone).await.unwrap();
}

#[tokio::test]
async fn nothing_is_recorded_until_somebody_turns_it_on() {
    let mut filmed = Filmed::start().await.with_a_camera().await;

    filmed.starts_to_print().await;

    for layer in 1..=LAYERS {
        filmed.reaches_layer(layer);
    }

    filmed.ends_its_print().await;
    filmed.changes(json!({"enabled": true})).await;

    let frames = filmed.prints_it_all().await;

    assert_eq!(frames[0]["framefile"], "1/frame000001.jpg");
    assert_eq!(filmed.hears_render("success").await["framecount"], "8");
}

#[tokio::test]
async fn a_print_yields_a_video_and_its_preview_told_as_the_plugin_tells_it() {
    let mut filmed = Filmed::turned_on(json!({"duplicatelastframe": 2})).await;

    let frames = filmed.prints_it_all().await;

    assert_eq!(
        frames[1],
        json!({
            "action": "newframe",
            "status": "success",
            "frame": "2",
            "framefile": "1/frame000002.jpg",
        })
    );

    let started = filmed.hears_render("started").await;

    assert_eq!(started["framecount"], "5");
    assert_eq!(
        started["settings"],
        json!({"framerate": 30, "crf": 23, "pixelformat": "yuv420p"})
    );

    let running = filmed.hears_render("running").await;

    assert!(running["progress"].is_u64(), "{running}");

    let done = filmed.hears_render("success").await;
    let video = done["filename"].as_str().unwrap();
    let preview = done["previewimage"].as_str().unwrap();

    assert!(video.starts_with("timelapse_tower.gcode_"));
    assert_eq!(video.strip_suffix(".mp4"), preview.strip_suffix(".jpg"));
    assert_eq!(done["printfile"], "tower.gcode");
    assert_eq!(filmed.videos(), [preview, video]);

    let inside = fs::read(filmed.printer.at("timelapse").join(video)).unwrap();
    let pictures = inside
        .windows(3)
        .filter(|bytes| *bytes == [0xff, 0xd8, 0xff])
        .count();

    assert_eq!(pictures, 5);

    filmed.frames_are_swept().await;
}

#[tokio::test]
async fn a_print_filmed_by_the_real_ffmpeg_plays_in_a_browser() {
    let is_there = |program: &str| {
        env::var_os("PATH")
            .is_some_and(|paths| env::split_paths(&paths).any(|dir| dir.join(program).is_file()))
    };

    if !is_there("ffmpeg") || !is_there("ffprobe") {
        eprintln!("skipped: there is no ffmpeg here");
        return;
    }

    let printer = Printer::start_beside_klipper_configured(
        no_computer(),
        Limits {
            camera_picture: Duration::from_secs(10),
            ..limits()
        },
        Config::default(),
    )
    .await;

    printer.put(&format!("gcodes/{FILE}"), gcode_with_layers());

    let mut filmed = Filmed {
        client: printer.connect().await,
        heard: VecDeque::new(),
        printer,
        programs: tempfile::tempdir().unwrap(),
    }
    .with_a_camera()
    .await;

    filmed.changes(json!({"enabled": true})).await;
    filmed.prints_it_all().await;

    let done = filmed.hears_render("success").await;
    let video = filmed
        .printer
        .at("timelapse")
        .join(done["filename"].as_str().unwrap());

    let probed = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-count_frames",
            "-show_streams",
            "-of",
            "json",
        ])
        .arg(&video)
        .output()
        .unwrap();

    let probed: Value = serde_json::from_slice(&probed.stdout).unwrap();
    let stream = &probed["streams"][0];
    let contents = fs::read(&video).unwrap();
    let place_of = |name: &[u8]| {
        contents
            .windows(name.len())
            .position(|bytes| bytes == name)
            .unwrap()
    };

    assert_eq!(stream["codec_name"], "h264");
    assert_eq!(stream["pix_fmt"], "yuv420p");
    assert_eq!(stream["nb_read_frames"], "8");
    assert!(place_of(b"moov") < place_of(b"mdat"));

    let preview = filmed
        .printer
        .at("timelapse")
        .join(done["previewimage"].as_str().unwrap());

    assert!(fs::read(preview).unwrap().starts_with(&[0xff, 0xd8]));
}

#[tokio::test]
async fn the_settings_are_told_and_changed_as_mainsail_does() {
    let mut filmed = Filmed::start().await.with_a_camera().await;

    let told = filmed.asks(GET_SETTINGS, json!({})).await;
    let known: BTreeSet<&str> = told
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();

    for expected in [
        "autorender",
        "blockedsettings",
        "camera",
        "constant_rate_factor",
        "duplicatelastframe",
        "enabled",
        "extraoutputparams",
        "gcode_verbose",
        "hyperlapse_cycle",
        "mode",
        "output_framerate",
        "park_custom_pos_dz",
        "park_time",
        "parkhead",
        "parkpos",
        "previewimage",
        "saveframes",
        "stream_delay_compensation",
        "targetlength",
        "time_format_code",
        "variable_fps",
    ] {
        assert!(known.contains(expected), "{expected}");
    }

    assert_eq!(told["enabled"], false);
    assert_eq!(told["mode"], "layermacro");

    let changed = filmed
        .changes(json!({"output_framerate": 24, "mode": "hyperlapse"}))
        .await;

    assert_eq!(changed["output_framerate"], 24);
    assert_eq!(changed["mode"], "hyperlapse");

    let posted = filmed
        .printer
        .http(
            "POST /machine/timelapse/settings?enabled=true&output_framerate=25",
            &[],
            b"",
        )
        .await
        .json();

    assert_eq!(posted["result"]["enabled"], true);
    assert_eq!(posted["result"]["output_framerate"], 25);

    let refused = filmed
        .client
        .ask(POST_SETTINGS, json!({"output_framerate": 0}))
        .await;

    assert_eq!(refused["error"]["code"], 400);

    let mut filmed = filmed.restarted_with(limits()).await;

    let kept = filmed.asks(GET_SETTINGS, json!({})).await;

    assert_eq!(kept["output_framerate"], 25);
    assert_eq!(kept["mode"], "hyperlapse");
    assert_eq!(kept["enabled"], true);
}

#[tokio::test]
async fn settings_the_plugin_left_in_the_database_count_and_so_does_a_change_made_there() {
    let mut filmed = Filmed::start().await.with_a_camera().await;

    let kept = json!({
        "namespace": "timelapse",
        "key": "config",
        "value": {"enabled": true, "crf_of_a_later_version": 4, "output_framerate": 12},
    });

    filmed.asks("server.database.post_item", kept).await;

    let told = filmed.asks(GET_SETTINGS, json!({})).await;

    assert_eq!(told["enabled"], true);
    assert_eq!(told["output_framerate"], 12);

    filmed.changes(json!({"duplicatelastframe": 0})).await;

    let kept = filmed
        .asks(
            "server.database.get_item",
            json!({"namespace": "timelapse", "key": "config"}),
        )
        .await;

    assert_eq!(kept["value"]["crf_of_a_later_version"], 4);
    assert_eq!(kept["value"]["output_framerate"], 12);
}

#[tokio::test]
async fn the_last_frame_can_be_fetched_and_the_frames_packed() {
    let mut filmed = Filmed::turned_on(json!({"autorender": false})).await;

    let before = filmed.asks(LAST_FRAME, json!({})).await;

    filmed.prints_it_all().await;

    let last = filmed.asks(LAST_FRAME, json!({})).await;
    let path = last["lastframefile"].as_str().unwrap();
    let picture = filmed
        .printer
        .get(&format!("/server/files/timelapse_frames/{path}"))
        .await;

    assert_eq!(before, json!({"framecount": 0, "lastframefile": ""}));
    assert_eq!(last["framecount"], LAYERS);
    assert_eq!(picture.status, 200);
    assert!(picture.body.starts_with(&[0xff, 0xd8]));

    let packed = filmed.asks(SAVE_FRAMES, json!({})).await;
    let archive = packed["zipfile"].as_str().unwrap();

    assert_eq!(packed["status"], "finished");
    assert_eq!(filmed.videos(), [archive]);
}

#[tokio::test]
async fn once_the_macro_calls_it_alone_decides_when_a_frame_is_taken() {
    let mut filmed = Filmed::turned_on(json!({"duplicatelastframe": 0})).await;

    filmed.starts_to_print().await;
    filmed.prints_layers([1]).await;

    let not_by_the_clock = Map::from_iter([("hyperlapse".to_owned(), json!("False"))]);

    for _ in 0..2 {
        filmed
            .printer
            .klipper()
            .call_remote_method("timelapse_newframe", &not_by_the_clock)
            .unwrap();
        filmed.hears_frame().await;
    }

    filmed.reaches_layer(2);
    filmed.reaches_layer(3);
    filmed.ends_its_print().await;

    assert_eq!(filmed.hears_render("success").await["framecount"], "3");
}

#[tokio::test]
async fn our_camera_runs_from_the_first_layer_to_the_last_so_no_frame_waits_for_it() {
    let mut filmed = Filmed::turned_on(json!({"autorender": false})).await;

    filmed.starts_to_print().await;

    filmed.prints_layers([1]).await;

    let running = filmed.started_cameras();

    for layer in 2..=LAYERS {
        sleep(2 * limits().cameras.linger).await;
        filmed.prints_layers([layer]).await;
    }

    assert_eq!(filmed.started_cameras(), running);

    filmed.ends_its_print().await;
    is_gone(*running.last().unwrap()).await;
}

#[tokio::test]
async fn frames_are_taken_by_the_clock_when_asked_to() {
    let mut filmed = Filmed::turned_on(json!({"mode": "hyperlapse", "hyperlapse_cycle": 1})).await;

    filmed.starts_to_print().await;
    filmed
        .hears(|event| event["framefile"] == "1/frame000002.jpg")
        .await;
}

#[tokio::test]
async fn our_macros_are_told_how_to_park_and_told_again_after_a_change() {
    let mut filmed = Filmed::start().await;

    filmed.has_macros(TIMELAPSE.contents).await;
    filmed
        .klipper_runs("ENABLE=False VERBOSE=False PARK_ENABLE=False")
        .await;
    filmed
        .changes(json!({"enabled": true, "parkhead": true}))
        .await;
    filmed
        .klipper_runs("ENABLE=True VERBOSE=False PARK_ENABLE=True")
        .await;
}

#[tokio::test]
async fn the_macros_of_the_plugin_are_let_go_whether_a_frame_came_or_not() {
    let theirs = "[gcode_macro TIMELAPSE_TAKE_FRAME]\nvariable_takingframe: False\ngcode:\n  M400\n\n\
                  [gcode_macro TIMELAPSE_RENDER]\nvariable_render: False\ngcode:\n  M400\n";
    let let_go = "SET_GCODE_VARIABLE MACRO=TIMELAPSE_TAKE_FRAME VARIABLE=takingframe VALUE=False";
    let render_let_go = "SET_GCODE_VARIABLE MACRO=TIMELAPSE_RENDER VARIABLE=render VALUE=False";

    let filmed = Filmed::start().await;

    filmed.has_macros(theirs).await;
    filmed
        .printer
        .klipper()
        .until(|klipper| {
            klipper
                .subscriptions()
                .iter()
                .any(|selection| format!("{selection:?}").contains("takingframe"))
        })
        .await;

    for (method, script) in [
        ("timelapse_newframe", let_go),
        ("timelapse_render", render_let_go),
    ] {
        filmed
            .printer
            .klipper()
            .call_remote_method(method, &Map::new())
            .unwrap();
        filmed.klipper_runs(script).await;
    }
}

#[tokio::test]
async fn a_print_that_begins_stops_the_video_which_is_made_again_after_it() {
    let mut filmed = Filmed::turned_on(json!({"duplicatelastframe": 0})).await;

    filmed.films("film_lasts", "");
    filmed.prints_it_all().await;

    let first = filmed.is_filming(1).await;

    filmed.starts_to_print().await;

    let given_up = filmed.hears_render("skipped").await;

    assert!(given_up["msg"].as_str().unwrap().contains("a print began"));

    is_gone(first).await;

    assert_eq!(filmed.videos(), Vec::<String>::new());

    filmed.prints_layers(1..=LAYERS).await;
    filmed.films_as_always("film_lasts");
    filmed.is_filming(1).await;
    filmed.ends_its_print().await;

    for _ in 0..2 {
        assert_eq!(
            filmed.hears_render("success").await["framecount"],
            LAYERS.to_string()
        );
    }

    assert_eq!(filmed.videos().len(), 4);

    filmed.frames_are_swept().await;
}

#[tokio::test]
async fn a_print_goes_on_being_filmed_after_we_restart_in_the_middle_of_it() {
    let mut filmed = Filmed::turned_on(json!({"duplicatelastframe": 0})).await;

    filmed.starts_to_print().await;
    filmed.prints_layers([1]).await;

    let mut filmed = filmed.restarted_with(limits()).await;

    filmed
        .status_that(|status| status["is_recording"] == true && status["frames"] == 1)
        .await;

    let later = filmed.prints_layers(2..=LAYERS).await;

    filmed.ends_its_print().await;

    assert_eq!(later[0]["framefile"], "1/frame000002.jpg");
    assert_eq!(
        filmed.hears_render("success").await["framecount"],
        LAYERS.to_string()
    );
}

#[tokio::test]
async fn a_print_that_ended_while_we_were_away_still_gets_its_video() {
    let mut filmed = Filmed::turned_on(json!({"duplicatelastframe": 0})).await;

    filmed.starts_to_print().await;
    filmed.prints_layers(1..=LAYERS).await;

    let Filmed {
        printer,
        programs,
        client,
        ..
    } = filmed;

    drop(client);

    let printer = printer
        .stopped_while(|klipper| klipper.advance(LONGEST_PRINT).unwrap())
        .await
        .started_configured(
            a_computer(programs.path()),
            limits(),
            config(programs.path()),
        )
        .await;

    let mut filmed = Filmed {
        client: printer.connect().await,
        heard: VecDeque::new(),
        printer,
        programs,
    };

    filmed.status_that(|status| status["frames"] == 0).await;

    assert_eq!(filmed.videos().len(), 2);
}

#[tokio::test]
async fn a_video_we_were_stopped_in_is_begun_again_but_not_for_ever() {
    let mut filmed = Filmed::turned_on(json!({"duplicatelastframe": 0})).await;

    filmed.films("film_lasts", "");
    filmed.prints_it_all().await;

    for times in 1..=3 {
        let pid = filmed.is_filming(times).await;

        filmed = filmed.restarted_with(limits()).await;
        is_gone(pid).await;
    }

    let offered = filmed
        .status_that(|status| status["trouble"].is_string())
        .await;

    assert_eq!(offered["is_waiting_to_be_rendered"], false);
    assert_eq!(offered["frames"], LAYERS);
    assert!(offered["trouble"].as_str().unwrap().contains("3 times"));

    filmed.films_as_always("film_lasts");

    let done = filmed.asks(RENDER, json!({})).await;

    assert_eq!(done["status"], "success");

    let videos = filmed.videos();
    let finished = videos.iter().filter(|name| !name.starts_with('.')).count();

    assert_eq!(finished, 2, "{videos:?}");
}

#[tokio::test]
async fn a_full_disk_costs_frames_and_videos_but_never_the_print_or_what_is_kept() {
    let mut filmed = Filmed::turned_on(json!({"autorender": false})).await;

    filmed.prints_it_all().await;

    let full = Limits {
        left_free_on_disk: u64::MAX,
        ..limits()
    };
    let mut filmed = filmed.restarted_with(full).await;

    let refused = filmed.asks(RENDER, json!({})).await;

    assert_eq!(refused["status"], "error");
    assert_eq!(filmed.videos(), Vec::<String>::new());
    assert_eq!(filmed.printer.names("timelapse_frames/1").len(), 3);

    let mut filmed = filmed.restarted_with(limits()).await;

    assert_eq!(filmed.asks(RENDER, json!({})).await["status"], "success");

    let full = Limits {
        left_free_on_disk: u64::MAX,
        ..limits()
    };
    let mut filmed = filmed.restarted_with(full).await;

    let frames = filmed.prints_it_all().await;

    assert!(frames.iter().all(|frame| frame["status"] == "error"));

    let status = filmed.asks(STATUS, json!({})).await;

    assert_eq!(status["frames"], 0);
    assert_eq!(status["missed_frames"], LAYERS);
}

#[tokio::test]
async fn a_camera_that_is_away_costs_its_frames_and_nothing_else() {
    let mut filmed = Filmed::turned_on(json!({"duplicatelastframe": 0})).await;

    filmed.starts_to_print().await;
    filmed.prints_layers([1]).await;
    filmed.films("crash", "the camera is gone");

    let missed = filmed.prints_layers([2]).await;

    filmed.films_as_always("crash");

    let status = filmed.asks(STATUS, json!({})).await;

    assert_eq!(missed[0], json!({"action": "newframe", "status": "error"}));
    assert_eq!(status["missed_frames"], 1);
    assert!(status["trouble"].is_string());

    filmed.changes(json!({"camera": "nobody"})).await;
    filmed.prints_layers([3]).await;
    filmed.ends_its_print().await;

    let done = filmed.hears_render("success").await;

    assert_eq!(done["framecount"], "1");
    assert!(
        done["msg"]
            .as_str()
            .unwrap()
            .contains("2 frames are missing")
    );
}

#[tokio::test]
async fn without_ffmpeg_the_video_is_refused_in_words_and_its_frames_are_kept() {
    let mut filmed = Filmed::turned_on(json!({"duplicatelastframe": 0})).await;

    filmed.starts_to_print().await;
    filmed.prints_layers(1..=LAYERS).await;

    let program = filmed.programs.path().join("ffmpeg");
    let aside = filmed.programs.path().join("aside");

    fs::rename(&program, &aside).unwrap();

    let mut filmed = filmed.restarted_with(limits()).await;

    filmed
        .status_that(|status| {
            status["is_recording"] == true
                && status["trouble"]
                    .as_str()
                    .is_some_and(|trouble| trouble.contains("ffmpeg"))
        })
        .await;
    filmed.ends_its_print().await;

    let refused = filmed.hears_render("error").await;

    assert!(
        refused["msg"].as_str().unwrap().contains("ffmpeg"),
        "{refused}"
    );

    let status = filmed.asks(STATUS, json!({})).await;

    assert_eq!(status["frames"], LAYERS);
    assert!(status["trouble"].as_str().unwrap().contains("ffmpeg"));

    fs::rename(aside, program).unwrap();

    let mut filmed = filmed.restarted_with(limits()).await;

    assert_eq!(filmed.asks(RENDER, json!({})).await["status"], "success");
}

#[tokio::test]
async fn what_ffmpeg_said_is_told_when_no_encoder_made_the_video() {
    let mut filmed = Filmed::turned_on(json!({"duplicatelastframe": 0})).await;

    filmed.films("film_fails", "Unknown encoder 'libx264'");
    filmed.prints_it_all().await;

    let failed = filmed.hears_render("error").await;

    assert_eq!(failed["framecount"], LAYERS.to_string());
    assert!(
        failed["cmdresponse"]
            .as_str()
            .unwrap()
            .contains("Unknown encoder")
    );
    assert_eq!(filmed.videos(), Vec::<String>::new());
}

#[tokio::test]
async fn a_cancelled_print_gets_its_video_only_when_somebody_asks() {
    let mut filmed = Filmed::turned_on(json!({"duplicatelastframe": 0})).await;

    let without_frames = filmed.asks(RENDER, json!({})).await;

    filmed.starts_to_print().await;
    filmed.prints_layers([1, 2]).await;

    let during_the_print = filmed.asks(RENDER, json!({})).await;

    assert_eq!(without_frames["status"], "skipped");
    assert_eq!(during_the_print["status"], "skipped");

    filmed.cancels_its_print().await;

    assert_eq!(filmed.hears_render("success").await["framecount"], "2");

    filmed.starts_to_print().await;
    filmed.prints_layers([1]).await;
    filmed.cancels_its_print().await;

    let kept = filmed
        .status_that(|status| status["is_recording"] == false)
        .await;

    assert_eq!(kept["is_waiting_to_be_rendered"], false);
    assert_eq!(kept["frames"], 1);
    assert_eq!(filmed.asks(RENDER, json!({})).await["framecount"], "1");
}

#[tokio::test]
async fn a_refused_frame_leaves_no_scratch_behind_even_when_ffmpeg_opens_late() {
    let mut filmed = Filmed::turned_on(json!({"autorender": false, "duplicatelastframe": 0})).await;

    filmed.prints_it_all().await;

    let first_frame = filmed.printer.at("timelapse_frames/1/frame000001.jpg");
    let mut padded = fs::read(&first_frame).unwrap();

    padded.extend(vec![0; 256 * 1024]);
    fs::write(&first_frame, padded).unwrap();

    let videos_folder = filmed.printer.at("timelapse");

    filmed.films("film_opens_late", videos_folder.to_str().unwrap());
    filmed.films("film_lasts", "");

    let request = filmed.client.send(RENDER, json!({})).await;
    let pid = filmed.is_filming(1).await;

    fs::remove_file(filmed.printer.at("timelapse_frames/1/frame000002.jpg")).unwrap();
    filmed.films_as_always("film_lasts");

    let refused = loop {
        let mut message = filmed.client.receive().await;

        if message["id"] == request {
            break message["result"].take();
        }

        filmed.keep_if_it_is_an_event(message);
    };

    is_gone(pid).await;
    filmed.wrote_late().await;

    assert_eq!(refused["status"], "error");
    assert_eq!(filmed.videos(), Vec::<String>::new());
}

#[tokio::test]
async fn a_print_that_begins_leaves_no_scratch_behind_even_when_ffmpeg_opens_late() {
    let mut filmed = Filmed::turned_on(json!({"duplicatelastframe": 0})).await;

    let videos_folder = filmed.printer.at("timelapse");

    filmed.films("film_opens_late", videos_folder.to_str().unwrap());
    filmed.films("film_lasts", "");
    filmed.prints_it_all().await;

    let pid = filmed.is_filming(1).await;

    filmed.starts_to_print().await;

    let skipped = filmed.hears_render("skipped").await;

    is_gone(pid).await;
    filmed.wrote_late().await;

    assert!(skipped["msg"].as_str().unwrap().contains("a print began"));
    assert_eq!(filmed.videos(), Vec::<String>::new());
}
