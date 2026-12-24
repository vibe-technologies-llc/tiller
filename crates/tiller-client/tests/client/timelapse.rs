use std::{collections::BTreeMap, time::Duration};

use serde_json::{Map, Value, json};
use tiller_client::{
    Action, CallError, FilmProbe, Films, Notice, Offer, Page, Phase, Reason, Session, SessionError,
    SessionOptions, SettingKnob, ShownSetting, TimelapseBlank, TimelapseChoices, TimelapseDeed,
    TimelapseHead, TimelapseReason, ToSetUp, Tone, Topic,
};
use tiller_protocol::{
    Request,
    calls::{server::ClientKind, timelapse::TimelapseSettings},
};

const NOW: Duration = Duration::from_hours(499_475);
const MODIFIED: f64 = 1_798_100_000.0;
const NOTHING_ASKED: [Value; 0] = [];
const NOTHING_TOLD: [Notice; 0] = [];

struct Bench {
    session: Session,
    components: Vec<&'static str>,
    settings: Map<String, Value>,
    status: Value,
    last_picture: Value,
    cameras: Value,
    films: Vec<Value>,
    print: Value,
    macros: &'static str,
    refusals: BTreeMap<&'static str, &'static str>,
    render: Value,
    asked: Vec<(String, Value)>,
}

fn camera(name: &str) -> Value {
    json!({
        "name": name, "location": "printer", "service": "mjpegstreamer-adaptive", "enabled": true,
        "icon": "mdiWebcam", "target_fps": 15, "target_fps_idle": 5, "stream_url": "",
        "snapshot_url": format!("http://host:7125/tiller/camera/id-{name}?action=snapshot"),
        "flip_horizontal": false, "flip_vertical": false, "rotation": 0, "aspect_ratio": "4:3",
        "extra_data": {}, "source": "database", "uid": format!("id-{name}")
    })
}

fn a_file(name: &str, size: u64, age: f64) -> Value {
    json!({"filename": name, "size": size, "modified": MODIFIED - age, "permissions": "rw"})
}

fn status(frames: u32) -> Value {
    json!({
        "print": "plates/benchy.gcode", "is_recording": false, "frames": frames, "missed_frames": 0,
        "last_frame": (frames > 0).then(|| format!("3/frame{frames:06}.jpg")),
        "is_waiting_to_be_rendered": false, "render_progress": null, "trouble": null
    })
}

impl Bench {
    fn new() -> Self {
        let settings = serde_json::to_value(TimelapseSettings::default()).unwrap();

        Self {
            session: Session::new(SessionOptions::new("test", "1", ClientKind::Other)),
            components: vec!["file_manager", "webcam", "tiller", "timelapse"],
            settings: settings.as_object().unwrap().clone(),
            status: status(0),
            last_picture: json!({"framecount": 0, "lastframefile": ""}),
            cameras: json!([camera("front")]),
            films: Vec::new(),
            print: json!({"state": "standby", "filename": ""}),
            macros: "gcode_macro PRINT_START",
            refusals: BTreeMap::new(),
            render: json!({"action": "render", "status": "skipped", "msg": "no frames to render, skip"}),
            asked: Vec::new(),
        }
    }

    fn stock(mut self) -> Self {
        self.components.retain(|component| *component != "tiller");
        self
    }

    fn set(mut self, setting: &str, value: Value) -> Self {
        self.settings.insert(setting.to_owned(), value);
        self
    }

    fn with_pictures(mut self, frames: u32) -> Self {
        self.status = status(frames);
        self.last_picture = json!({
            "framecount": frames,
            "lastframefile": format!("frame{frames:06}.jpg")
        });
        self
    }

    fn printing(mut self) -> Self {
        self.print = json!({
            "state": "printing", "filename": "plates/benchy.gcode", "print_duration": 600.0,
            "info": {"current_layer": 4, "total_layer": 100}
        });
        self
    }

    fn recording(mut self, frames: u32) -> Self {
        self = self
            .printing()
            .set("enabled", json!(true))
            .with_pictures(frames);
        self.status["is_recording"] = json!(true);
        self
    }

    fn open(mut self) -> Self {
        self.connect();
        self
    }

    fn connect(&mut self) {
        self.session.opened(NOW);
        self.session.read_timelapse();
        self.session
            .read_files(&Films::folder(), tiller_client::Depth::Here);
        self.converse();

        assert_eq!(self.session.phase(), Phase::Live);

        self.session.take_changes();
        self.asked.clear();
    }

    fn converse(&mut self) {
        while let Some(frame) = self.session.next_frame() {
            self.answer(&frame);
        }
    }

    fn answer(&mut self, frame: &str) {
        let request: Request = serde_json::from_str(frame).unwrap();
        let params = serde_json::to_value(&request).unwrap()["params"].clone();

        let mut answer = match self.refusals.get(request.method.as_str()) {
            Some(words) => json!({"error": {"code": 400, "message": words}}),
            None => match self.result(&request.method, &params) {
                Some(result) => json!({"result": result}),
                None => json!({"error": {"code": -32601, "message": "Method not found"}}),
            },
        };

        answer["jsonrpc"] = json!("2.0");
        answer["id"] = serde_json::to_value(&request.id).unwrap();

        self.asked.push((request.method, params));
        self.session.received(NOW, &answer.to_string()).unwrap();
    }

    fn result(&mut self, method: &str, params: &Value) -> Option<Value> {
        Some(match method {
            "server.info" => json!({
                "klippy_connected": true, "klippy_state": "ready",
                "moonraker_version": "v0.9.3", "components": self.components
            }),
            "printer.info" => json!({"state": "ready", "state_message": ""}),

            "printer.objects.list" => {
                json!({"objects": ["print_stats", "virtual_sdcard", "toolhead", self.macros]})
            }

            "printer.objects.subscribe" => json!({"eventtime": 1.0, "status": {
                self.macros: {},
                "print_stats": self.print,
                "virtual_sdcard": {"is_active": false, "progress": 0.0},
                "toolhead": {
                    "axis_minimum": [0, 0, 0, 0], "axis_maximum": [200, 200, 200, 0],
                    "max_accel": 3000, "max_velocity": 300
                }
            }}),

            "server.files.roots" => json!([
                {"name": "timelapse", "path": "/data/timelapse", "permissions": "rw"}
            ]),

            "server.files.get_directory" => json!({
                "dirs": [], "files": self.films, "disk_usage": {"total": 9, "used": 1, "free": 8},
                "root_info": {"name": "timelapse", "permissions": "rw"}
            }),

            "server.files.delete_file" => {
                let path = params["path"].as_str().unwrap();

                json!({
                    "item": {"path": path, "root": "timelapse", "size": 1, "modified": 1.0, "permissions": "rw"},
                    "action": "delete_file"
                })
            }

            "server.webcams.list" => json!({"webcams": self.cameras}),
            "server.gcode_store" => json!({"gcode_store": []}),
            "server.temperature_store" => json!({}),

            "machine.timelapse.get_settings" => json!(self.settings),

            "machine.timelapse.post_settings" => {
                self.settings.extend(params.as_object().unwrap().clone());
                json!(self.settings)
            }

            "machine.timelapse.lastframeinfo" => self.last_picture.clone(),
            "machine.timelapse.render" => self.render.clone(),
            "machine.timelapse.saveframes" => json!({"action": "saveframes", "status": "finished"}),

            "tiller.timelapse.status" if self.components.contains(&"tiller") => self.status.clone(),

            _ => return None,
        })
    }

    fn hear(&mut self, method: &str, params: &Value) {
        let told = json!({"jsonrpc": "2.0", "method": method, "params": params});

        self.session.received(NOW, &told.to_string()).unwrap();
    }

    fn hear_of_the_timelapse(&mut self, event: &Value) {
        self.hear("notify_timelapse_event", &json!([event]));
    }

    fn asked_for(&mut self, method: &str) -> Vec<Value> {
        self.converse();

        self.asked
            .iter()
            .filter(|(asked, _)| asked == method)
            .map(|(_, params)| params.clone())
            .collect()
    }

    fn head(&self) -> TimelapseHead {
        TimelapseHead::of(&self.session).unwrap()
    }

    fn fact(&self, label: &str) -> Option<String> {
        self.head()
            .facts
            .into_iter()
            .find(|fact| fact.label == label)
            .map(|fact| fact.value)
    }

    fn choices(&self) -> TimelapseChoices {
        TimelapseChoices::of(&self.session).unwrap()
    }

    fn setting(&self, name: &str) -> ShownSetting {
        let choices = self.choices();

        choices
            .first
            .into_iter()
            .chain(choices.folds.into_iter().flat_map(|fold| fold.settings))
            .find(|shown| shown.setting == name)
            .unwrap_or_else(|| panic!("{name} is not shown"))
    }

    fn press(&mut self, action: &Action) -> Result<(), SessionError> {
        self.session.press(NOW, action, None).map(|_| ())
    }

    fn reason(&self, action: &Action) -> Option<Reason> {
        self.session.offer(action).reason().cloned()
    }

    fn films(&self) -> Films {
        Films::of(&self.session, Films::AT_ONCE, NOW, |_| 0)
    }
}

#[test]
fn one_switch_turns_it_on_and_sends_nothing_else() {
    let mut bench = Bench::new().open();

    assert_eq!(bench.head().headline, "Off");
    assert_eq!(bench.head().picture, None);

    bench.press(&bench.choices().switch.turned(true)).unwrap();

    assert!(bench.choices().switch.is_on());
    assert_eq!(
        bench.asked_for("machine.timelapse.post_settings"),
        [json!({"enabled": true})]
    );
    assert_eq!(bench.head().headline, "Ready for the next print");
    assert_eq!(bench.fact("Camera").as_deref(), Some("front"));
    assert!(
        bench
            .head()
            .picture
            .unwrap()
            .starts_with("/tiller/camera/id-front?action=snapshot&at=")
    );
}

#[test]
fn changes_made_while_one_is_on_its_way_go_together_after_it() {
    let mut bench = Bench::new().open();

    let action = |bench: &Bench, setting: &str, value: f64| bench.setting(setting).at(value);

    bench
        .press(&action(&bench, "output_framerate", 24.0))
        .unwrap();
    bench
        .press(&action(&bench, "constant_rate_factor", 20.0))
        .unwrap();
    bench
        .press(&action(&bench, "constant_rate_factor", 18.0))
        .unwrap();
    bench
        .press(&action(&bench, "stream_delay_compensation", 0.5))
        .unwrap();

    assert!(matches!(
        bench.setting("constant_rate_factor").knob,
        SettingKnob::Number { value, .. } if (value - 18.0).abs() < f64::EPSILON
    ));
    assert_eq!(
        bench.asked_for("machine.timelapse.post_settings"),
        [
            json!({"output_framerate": 24}),
            json!({"constant_rate_factor": 18, "stream_delay_compensation": 0.5}),
        ]
    );
    assert_eq!(bench.session.take_changes().answers.len(), 4);

    bench
        .press(&action(&bench, "output_framerate", 24.0))
        .unwrap();

    assert_eq!(bench.asked_for("machine.timelapse.post_settings").len(), 2);
}

#[test]
fn a_refused_change_springs_back() {
    let mut bench = Bench::new().open();

    bench
        .refusals
        .insert("machine.timelapse.post_settings", "Invalid value");
    bench.press(&bench.choices().switch.turned(true)).unwrap();

    assert!(bench.choices().switch.is_on());

    bench.converse();

    let answers = bench.session.take_changes().answers;

    assert!(!bench.choices().switch.is_on());
    assert!(answers.iter().any(|answer| answer.problem.is_some()));
}

#[test]
fn a_change_that_was_not_answered_is_lost_and_never_sent_again() {
    let mut bench = Bench::new().open();

    bench.press(&bench.choices().switch.turned(true)).unwrap();
    bench
        .press(&bench.setting("autorender").turned(false))
        .unwrap();
    bench.session.closed();

    let answers = bench.session.take_changes().answers;

    assert_eq!(answers.len(), 2);
    assert!(!bench.choices().switch.is_on());
    assert_eq!(bench.head().headline, "Not connected");
    assert_eq!(
        bench.reason(&bench.choices().switch.turned(true)),
        Some(Reason::NotConnected)
    );

    bench.connect();

    assert_eq!(
        bench.asked_for("machine.timelapse.post_settings"),
        NOTHING_ASKED
    );
}

#[test]
fn numbers_keep_to_the_bounds_of_the_server_and_what_its_configuration_holds_stays() {
    let bench = Bench::new()
        .set("blockedsettings", json!(["autorender"]))
        .open();

    let every = bench.setting("output_framerate");
    let blocked = bench.setting("autorender");

    assert_eq!(
        bench.reason(&every.at(500.0)),
        Some(
            TimelapseReason::NotOnTheScale {
                least: "1".to_owned(),
                most: "120".to_owned()
            }
            .into()
        )
    );
    assert_eq!(bench.reason(&every.at(120.0)), None);
    assert_eq!(
        blocked.refused.as_deref(),
        Some("It is set in the server's configuration")
    );
    assert_eq!(
        bench.reason(&blocked.turned(false)),
        Some(TimelapseReason::SetInConfiguration.into())
    );
}

#[test]
fn pictures_are_counted_as_they_come_and_the_missed_ones_with_their_reason() {
    let mut bench = Bench::new().recording(12).open();

    assert_eq!(bench.head().headline, "Recording benchy.gcode");
    assert_eq!(bench.fact("Pictures").as_deref(), Some("12"));
    assert_eq!(bench.fact("Missed").as_deref(), Some("0"));

    let before = bench.head().picture;

    bench.hear_of_the_timelapse(&json!({
        "action": "newframe", "status": "success", "frame": "13", "framefile": "3/frame000013.jpg"
    }));

    let after = bench.head();

    assert_ne!(after.picture, before);
    assert!(
        after
            .picture
            .unwrap()
            .starts_with("/server/files/timelapse_frames/3/frame000013.jpg?at=")
    );
    assert_eq!(after.caption, "Picture 13");
    assert_eq!(bench.asked_for("tiller.timelapse.status"), NOTHING_ASKED);

    bench.status = status(13);
    bench.status["is_recording"] = json!(true);
    bench.status["missed_frames"] = json!(1);
    bench.status["trouble"] = json!("the camera \"front\" gave no picture");
    bench.hear_of_the_timelapse(&json!({"action": "newframe", "status": "error"}));

    assert_eq!(bench.asked_for("tiller.timelapse.status").len(), 1);
    assert_eq!(bench.fact("Missed").as_deref(), Some("1"));
    assert_eq!(
        bench.head().trouble.as_deref(),
        Some("The camera \"front\" gave no picture.")
    );
}

#[test]
fn a_reading_that_changes_nothing_notes_nothing() {
    let mut bench = Bench::new().recording(12).open();

    bench.session.look_at_the_timelapse_again();
    bench.converse();

    assert_eq!(bench.asked_for("tiller.timelapse.status").len(), 1);
    assert!(!bench.session.take_changes().is_about(Topic::Timelapse));
}

#[test]
fn pictures_of_the_print_before_are_not_shown_as_those_of_this_one() {
    let mut bench = Bench::new()
        .with_pictures(80)
        .set("enabled", json!(true))
        .open();

    assert_eq!(bench.fact("Pictures").as_deref(), Some("80"));
    assert!(
        bench
            .head()
            .words
            .contains("The pictures of benchy.gcode are kept")
    );

    bench.hear(
        "notify_status_update",
        &json!([{"print_stats": {"state": "printing", "filename": "clip.gcode"}}, 2.0]),
    );

    assert_eq!(bench.asked_for("tiller.timelapse.status").len(), 1);
    assert_eq!(bench.head().headline, "Waiting for the first picture");
    assert_eq!(bench.fact("Pictures"), None);
    assert_eq!(bench.head().caption, "What the camera sees");
}

#[test]
fn a_video_is_made_only_when_there_is_something_to_make_it_of() {
    let render = TimelapseDeed::Render.into();
    let save = TimelapseDeed::SavePictures.into();

    let without = Bench::new().open();
    let with = Bench::new().with_pictures(5).open();
    let printing = Bench::new().recording(5).open();
    let printing_by_hand = Bench::new()
        .recording(5)
        .set("autorender", json!(false))
        .open();
    let at_moonraker = Bench::new().stock().recording(5).open();

    let no_pictures = Some(Reason::Timelapse(TimelapseReason::NoPictures));

    assert_eq!(without.reason(&render), no_pictures);
    assert_eq!(without.reason(&save), no_pictures);
    assert_eq!(with.reason(&render), None);
    assert_eq!(with.reason(&save), None);
    assert_eq!(
        printing.reason(&render),
        Some(TimelapseReason::MadeAfterThePrint.into())
    );
    assert_eq!(printing.reason(&save), Some(Reason::Printing));
    assert_eq!(printing_by_hand.reason(&render), None);
    assert_eq!(at_moonraker.reason(&render), Some(Reason::Printing));
}

#[test]
fn the_end_of_a_render_is_told_once_also_to_who_never_opened_the_page() {
    let mut bench = Bench::new();

    bench.session.opened(NOW);
    bench.converse();
    bench.session.take_changes();

    let done = json!({
        "action": "render", "status": "success", "framecount": "80",
        "filename": "timelapse_benchy.gcode_20261224_1031.mp4", "printfile": "plates/benchy.gcode",
        "msg": "Rendering Video successful"
    });

    bench.hear_of_the_timelapse(&json!({"action": "render", "status": "running", "progress": 40}));

    assert_eq!(bench.session.take_changes().told, NOTHING_TOLD);

    bench.hear_of_the_timelapse(&done);

    let told = bench.session.take_changes().told;

    assert_eq!(told.len(), 1);
    assert_eq!(told[0].title, "The time-lapse of benchy.gcode is ready");
    assert_eq!(bench.asked_for("tiller.timelapse.status"), NOTHING_ASKED);

    bench.hear_of_the_timelapse(&json!({
        "action": "render", "status": "error", "msg": "the time-lapse was not made: no space left"
    }));

    let told = bench.session.take_changes().told;

    assert_eq!(told[0].words, "The time-lapse was not made: no space left.");
}

#[test]
fn a_press_on_make_the_video_is_done_as_soon_as_it_is_under_way() {
    let mut bench = Bench::new().with_pictures(80).open();

    let ticket = bench
        .session
        .press(NOW, &TimelapseDeed::Render.into(), None)
        .unwrap();
    let call = bench.session.next_frame().unwrap();

    assert!(ticket.is_waiting());

    bench.hear_of_the_timelapse(&json!({"action": "render", "status": "running", "progress": 40}));

    assert!(!ticket.is_waiting());
    assert_eq!(bench.head().headline, "Making the video");
    assert_eq!(bench.head().rendering.unwrap().words, "40 %");
    assert_eq!(
        bench.reason(&TimelapseDeed::Render.into()),
        Some(TimelapseReason::BeingMade.into())
    );

    bench.answer(&call);

    assert_eq!(bench.session.take_changes().told, NOTHING_TOLD);
}

#[test]
fn a_video_put_off_says_so_to_who_asked_for_it() {
    let mut bench = Bench::new()
        .recording(5)
        .set("autorender", json!(false))
        .open();

    bench.render = json!({
        "action": "render", "status": "skipped", "msg": "the video is made once the print is over"
    });
    bench.press(&TimelapseDeed::Render.into()).unwrap();
    bench.converse();

    let told = bench.session.take_changes().told;

    assert_eq!(told.len(), 1);
    assert_eq!(told[0].words, "The video is made once the print is over.");
}

#[test]
fn parking_is_asked_about_when_it_would_begin_in_the_middle_of_a_print() {
    let idle = Bench::new().set("enabled", json!(true)).open();
    let printing = Bench::new().recording(5).open();

    let park = idle.setting("parkhead").turned(true);

    assert_eq!(idle.session.offer(&park), Offer::Ready);

    let Offer::Ask(question) = printing.session.offer(&park) else {
        panic!("nothing was asked");
    };

    assert_eq!(question.title, "Park the nozzle during this print?");
}

#[test]
fn what_parking_costs_is_told_for_the_print_there_is() {
    let words = |bench: &Bench| bench.choices().folds[0].words[1].clone();

    let without = Bench::new().open();
    let printing = Bench::new().recording(5).open();
    let slow = Bench::new().set("park_time", json!(5.0)).open();

    assert!(words(&without).contains("for a print of 200 layers"));
    assert!(words(&printing).contains("for this print of 100 layers"));
    assert_ne!(words(&slow), words(&without));
}

#[test]
fn only_a_nozzle_to_be_parked_needs_macros_here_and_every_picture_does_at_moonraker() {
    let to_set_up = |bench: &Bench| ToSetUp::of(&bench.session).map(|to_set_up| to_set_up.title);
    let on = || Bench::new().set("enabled", json!(true));

    let mut has_them = on().set("parkhead", json!(true));

    has_them.macros = "gcode_macro TIMELAPSE_TAKE_FRAME";

    assert_eq!(to_set_up(&on().open()), None);
    assert_eq!(
        to_set_up(&on().set("parkhead", json!(true)).open()),
        Some("The nozzle is not parked yet")
    );
    assert!(
        ToSetUp::of(&on().set("parkhead", json!(true)).open().session)
            .unwrap()
            .is_done_in_the_setup
    );
    assert_eq!(to_set_up(&has_them.open()), None);
    assert_eq!(
        to_set_up(&on().stock().open()),
        Some("Klipper lacks the macros for it")
    );
    assert!(
        !ToSetUp::of(&on().stock().open().session)
            .unwrap()
            .is_done_in_the_setup
    );
    assert_eq!(to_set_up(&Bench::new().stock().open()), None);
}

#[test]
fn a_print_that_does_not_tell_its_layers_is_named_as_the_reason() {
    let mut bench = Bench::new().printing().set("enabled", json!(true));

    bench.print["info"] = json!({"current_layer": null, "total_layer": null});

    let to_set_up = ToSetUp::of(&bench.open().session).unwrap();

    assert_eq!(to_set_up.title, "This print does not tell its layers");
    assert_eq!(
        to_set_up.line,
        "SET_PRINT_STATS_INFO CURRENT_LAYER={layer_num + 1}"
    );
}

#[test]
fn a_camera_is_chosen_by_its_name_once_there_are_several() {
    let mut several = Bench::new().set("enabled", json!(true));

    several.cameras = json!([camera("front"), camera("top")]);
    several = several.open();

    let one = Bench::new().open();
    let choice = several.setting("camera");

    several.press(&choice.choosing(1).unwrap()).unwrap();

    assert_eq!(
        several.asked_for("machine.timelapse.post_settings"),
        [json!({"camera": "top"})]
    );
    assert_eq!(several.fact("Camera").as_deref(), Some("top"));
    assert!(
        !one.choices()
            .first
            .iter()
            .any(|shown| shown.setting == "camera")
    );

    let list = json!({"webcams": [camera("front")]});

    several.hear("notify_webcams_changed", &json!([list]));

    assert_eq!(
        several.head().trouble.as_deref(),
        Some("The camera top is not there anymore. Choose another one below.")
    );
}

#[test]
fn without_a_camera_it_says_so_at_once() {
    let mut bench = Bench::new().set("enabled", json!(true));

    bench.cameras = json!([]);

    let head = bench.open().head();

    assert_eq!(head.headline, "On, but there is no camera");
    assert_eq!(head.tone, Tone::Warning);
}

#[test]
fn moonraker_with_its_plugin_is_shown_without_what_only_tillerd_knows() {
    let bench = Bench::new().stock().recording(7).open();

    assert_eq!(bench.head().headline, "Recording benchy.gcode");
    assert_eq!(bench.fact("Pictures").as_deref(), Some("7"));
    assert_eq!(bench.fact("Missed"), None);
    assert!(
        bench
            .head()
            .picture
            .unwrap()
            .starts_with("/server/files/timelapse_frames/frame000007.jpg?at=")
    );
}

#[test]
fn a_server_without_time_lapses_says_what_would_have_them() {
    let mut without = Bench::new();

    without.components.retain(|known| *known != "timelapse");
    without.connect();

    let mut unreadable = Bench::new();

    unreadable
        .refusals
        .insert("machine.timelapse.get_settings", "The store is broken");
    unreadable.connect();

    let blank = |bench: &Bench| TimelapseBlank::of(&bench.session).unwrap();

    assert_eq!(blank(&without).title, "No time-lapse here");
    assert_eq!(blank(&unreadable).words, "The store is broken");
    assert!(blank(&unreadable).can_try_again);

    unreadable.refusals.clear();
    unreadable.session.read_timelapse_again();
    unreadable.converse();

    assert_eq!(TimelapseBlank::of(&unreadable.session), None);
}

#[test]
fn films_come_newest_first_with_their_picture_and_go_with_it() {
    let mut bench = Bench::new();

    bench.films = vec![
        a_file("timelapse_old_20261201_0900.mp4", 2_000_000, 900.0),
        a_file("timelapse_benchy_20261224_1031.mp4", 3_400_000, 0.0),
        a_file("timelapse_benchy_20261224_1031.jpg", 40_000, 1.0),
        a_file("timelapse_benchy_20261224_1031_frames.zip", 90_000_000, 2.0),
        a_file("notes.txt", 5, 3.0),
    ];
    bench = bench.open();

    let films = bench.films();
    let names: Vec<_> = films
        .films
        .iter()
        .map(|film| {
            (
                film.name.as_str(),
                film.is_a_video(),
                film.picture.is_some(),
            )
        })
        .collect();

    assert_eq!(
        names,
        [
            ("benchy", true, true),
            ("benchy", false, false),
            ("old", true, false)
        ]
    );
    assert_eq!(films.more, 0);

    let delete = films.films[0].delete();

    let Offer::Ask(question) = bench.session.offer(&delete) else {
        panic!("nothing was asked");
    };

    assert_eq!(question.title, "Delete timelapse_benchy_20261224_1031.mp4?");

    bench.session.press(NOW, &delete, Some(&question)).unwrap();

    assert_eq!(
        bench.asked_for("server.files.delete_file"),
        [
            json!({"path": "timelapse/timelapse_benchy_20261224_1031.mp4"}),
            json!({"path": "timelapse/timelapse_benchy_20261224_1031.jpg"}),
        ]
    );
}

#[test]
fn a_film_is_measured_once_and_again_when_it_became_another() {
    let mut bench = Bench::new();

    bench.films = vec![a_file("timelapse_a_20261224_1031.mp4", 300, 0.0)];
    bench = bench.open();

    let next = |bench: &Bench| Films::next_to_measure(&bench.session, Films::AT_ONCE);
    let measure = |mut probe: FilmProbe| {
        probe.failed();
        probe
    };

    let probe = next(&bench).unwrap();

    assert_eq!(probe.next().unwrap().length, 300);

    bench.session.film_was_measured(measure(probe));

    assert_eq!(next(&bench), None);
    assert_eq!(bench.films().films[0].length, None);
}

#[test]
fn an_empty_shelf_says_when_the_first_video_comes() {
    let blank = Bench::new().open().films().blank.unwrap();

    assert_eq!(blank.title, "No videos yet");
}

#[test]
fn the_page_has_a_name_an_address_and_a_place_of_its_own() {
    assert_eq!(Page::from_slug("timelapse"), Some(Page::Timelapse));
    assert_eq!(Page::Timelapse.title(), "Time-lapse");
    assert!(!Page::MOST_USED.contains(&Page::Timelapse));
}

#[test]
fn a_render_and_packing_wait_for_a_setting_pressed_just_before() {
    let mut bench = Bench::new().with_pictures(5).open();

    let set = bench.setting("output_framerate").at(24.0);

    let setting = bench.session.press(NOW, &set, None).unwrap();
    let render = bench
        .session
        .press(NOW, &TimelapseDeed::Render.into(), None)
        .unwrap();
    let pack = bench
        .session
        .press(NOW, &TimelapseDeed::SavePictures.into(), None)
        .unwrap();

    let first = bench.session.next_frame().unwrap();

    assert!(first.contains("machine.timelapse.post_settings"));
    assert_eq!(bench.session.next_frame(), None);

    bench.answer(&first);

    let second = bench.session.next_frame().unwrap();

    assert!(second.contains("machine.timelapse.render"));
    assert!(matches!(setting.outcome(), Some(Ok(_))));
    assert!(render.is_waiting());
    assert!(pack.is_waiting());

    let rest: Vec<_> = std::iter::from_fn(|| bench.session.next_frame()).collect();

    assert!(
        !rest
            .iter()
            .any(|frame| frame.contains("machine.timelapse.saveframes"))
    );

    bench.answer(&second);

    for frame in rest {
        bench.answer(&frame);
    }

    let third = bench.session.next_frame().unwrap();

    assert!(third.contains("machine.timelapse.saveframes"));
    assert!(matches!(render.outcome(), Some(Ok(_))));
    assert!(pack.is_waiting());

    bench.answer(&third);
    bench.converse();

    assert!(matches!(pack.outcome(), Some(Ok(_))));
}

#[test]
fn a_refused_timelapse_setting_springs_back_and_a_render_behind_it_still_runs() {
    let mut bench = Bench::new().with_pictures(5).open();

    bench
        .refusals
        .insert("machine.timelapse.post_settings", "Invalid value");

    let set = bench.setting("output_framerate").at(24.0);
    let setting = bench.session.press(NOW, &set, None).unwrap();
    let render = bench
        .session
        .press(NOW, &TimelapseDeed::Render.into(), None)
        .unwrap();

    assert!(matches!(
        bench.setting("output_framerate").knob,
        SettingKnob::Number { value, .. } if (value - 24.0).abs() < f64::EPSILON
    ));

    let first = bench.session.next_frame().unwrap();

    assert!(first.contains("machine.timelapse.post_settings"));
    assert_eq!(bench.session.next_frame(), None);

    bench.answer(&first);

    let changes = bench.session.take_changes();
    let second = bench.session.next_frame().unwrap();

    assert!(matches!(
        setting.outcome(),
        Some(Err(CallError::Refused(problem))) if problem.message == "Invalid value"
    ));
    assert!(
        changes
            .answers
            .iter()
            .any(|answer| answer.call == setting.id() && answer.problem.is_some())
    );
    assert!(matches!(
        bench.setting("output_framerate").knob,
        SettingKnob::Number { value, .. } if (value - 30.0).abs() < f64::EPSILON
    ));
    assert!(second.contains("machine.timelapse.render"));

    bench.answer(&second);
    bench.converse();

    assert!(matches!(render.outcome(), Some(Ok(_))));
}

#[test]
fn a_render_waiting_when_the_link_drops_is_lost_and_never_sent_again() {
    let mut bench = Bench::new().with_pictures(5).open();

    let set = bench.setting("output_framerate").at(24.0);

    let setting = bench.session.press(NOW, &set, None).unwrap();
    let render = bench
        .session
        .press(NOW, &TimelapseDeed::Render.into(), None)
        .unwrap();

    assert!(bench.session.next_frame().is_some());
    assert_eq!(bench.session.next_frame(), None);

    bench.session.closed();

    assert!(matches!(setting.outcome(), Some(Err(CallError::Lost))));
    assert!(matches!(render.outcome(), Some(Err(CallError::Lost))));

    bench.connect();

    assert_eq!(
        bench.asked_for("machine.timelapse.post_settings"),
        NOTHING_ASKED
    );
    assert_eq!(bench.asked_for("machine.timelapse.render"), NOTHING_ASKED);
}

#[test]
fn a_waiting_timelapse_press_is_checked_again_before_it_is_sent() {
    let mut bench = Bench::new().with_pictures(5).open();

    let set = bench.setting("output_framerate").at(24.0);

    let setting = bench.session.press(NOW, &set, None).unwrap();
    let render = bench
        .session
        .press(NOW, &TimelapseDeed::Render.into(), None)
        .unwrap();
    let pack = bench
        .session
        .press(NOW, &TimelapseDeed::SavePictures.into(), None)
        .unwrap();

    let first = bench.session.next_frame().unwrap();

    bench.hear(
        "notify_status_update",
        &json!([{"print_stats": {"state": "printing", "filename": "clip.gcode"}}, 2.0]),
    );
    bench.answer(&first);
    bench.converse();

    assert!(matches!(setting.outcome(), Some(Ok(_))));
    assert!(matches!(
        render.outcome(),
        Some(Err(CallError::Refused(problem)))
            if problem.message == TimelapseReason::MadeAfterThePrint.to_string()
    ));
    assert!(matches!(
        pack.outcome(),
        Some(Err(CallError::Refused(problem))) if problem.message == Reason::Printing.to_string()
    ));
    assert_eq!(bench.asked_for("machine.timelapse.render"), NOTHING_ASKED);
    assert_eq!(
        bench.asked_for("machine.timelapse.saveframes"),
        NOTHING_ASKED
    );

    let mut idle = Bench::new().open();

    let turn_on = idle.choices().switch.turned(true);
    let park_nozzle = idle.setting("parkhead").turned(true);

    let enabled = idle.session.press(NOW, &turn_on, None).unwrap();
    let parked = idle.session.press(NOW, &park_nozzle, None).unwrap();
    let first = idle.session.next_frame().unwrap();

    idle.hear(
        "notify_status_update",
        &json!([{"print_stats": {"state": "printing", "filename": "clip.gcode"}}, 2.0]),
    );
    idle.answer(&first);
    idle.converse();

    assert!(matches!(enabled.outcome(), Some(Ok(_))));
    assert!(matches!(parked.outcome(), Some(Err(CallError::Refused(_)))));
    assert!(!idle.setting("parkhead").is_on());
    assert_eq!(
        idle.asked_for("machine.timelapse.post_settings"),
        [json!({"enabled": true})]
    );

    let mut printing = Bench::new().recording(5).open();

    let speed = printing.setting("output_framerate").at(24.0);
    let park_nozzle = printing.setting("parkhead").turned(true);
    let question = printing
        .session
        .offer(&park_nozzle)
        .question()
        .cloned()
        .unwrap();

    let slowed = printing.session.press(NOW, &speed, None).unwrap();
    let parked = printing
        .session
        .press(NOW, &park_nozzle, Some(&question))
        .unwrap();

    printing.converse();

    assert!(matches!(slowed.outcome(), Some(Ok(_))));
    assert!(matches!(parked.outcome(), Some(Ok(_))));
    assert!(printing.setting("parkhead").is_on());
    assert_eq!(
        printing.asked_for("machine.timelapse.post_settings"),
        [json!({"output_framerate": 24}), json!({"parkhead": true})]
    );
}
