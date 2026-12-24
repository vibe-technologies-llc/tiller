use serde_json::{Map, Value, json};
use tiller_client::{
    Action, FilmPart, Session, SessionOptions, ShownSetting, TimelapseChoices, TimelapseHead,
};
use tiller_protocol::{
    Request,
    calls::{server::ClientKind, timelapse::TimelapseSettings},
};

use super::{
    films::follow_the_films,
    measuring::{Due, Measuring},
    *,
};
use crate::{browser::since_the_epoch, controls::Controls, link::Link};

const POST: &str = "machine.timelapse.post_settings";
const FILM: &str = "timelapse_benchy.gcode_20261224_1031.mp4";

struct Bench {
    link: Link,
    settings: StoredValue<Map<String, Value>>,
    frames: StoredValue<u32>,
    _owner: Owner,
}

impl Bench {
    fn before_the_page_is_opened() -> Self {
        let owner = Owner::new();

        owner.set();

        let settings = serde_json::to_value(TimelapseSettings::default()).unwrap();
        let bench = Self {
            link: Link::over(Session::new(SessionOptions::new(
                "test",
                "1",
                ClientKind::Web,
            ))),
            settings: StoredValue::new(settings.as_object().unwrap().clone()),
            frames: StoredValue::new(80),
            _owner: owner,
        };

        bench
            .link
            .change(|session| session.opened(since_the_epoch()));
        bench.answer_everything();
        bench
    }

    fn open() -> Self {
        let bench = Self::before_the_page_is_opened();

        bench.link.read_timelapse();
        bench.link.read_files(&Films::folder(), Depth::Here);
        bench.answer_everything();
        bench
    }

    fn head(&self) -> Memo<Option<TimelapseHead>> {
        self.link.follow(Feed::Printer, TimelapseHead::of)
    }

    fn choices(&self) -> TimelapseChoices {
        self.link.read(TimelapseChoices::of).unwrap()
    }

    fn films(&self) -> Memo<Films> {
        follow_the_films(
            self.link,
            Signal::stored(since_the_epoch()),
            Signal::stored(Films::AT_ONCE),
        )
    }

    fn tell(&self, method: &str, params: &Value) {
        self.hear(&json!({"jsonrpc": "2.0", "method": method, "params": params}));
    }

    fn status(&self) -> Value {
        let frames = self.frames.get_value();

        json!({
            "print": "benchy.gcode", "is_recording": false, "frames": frames, "missed_frames": 0,
            "last_frame": format!("3/frame{frames:06}.jpg"), "is_waiting_to_be_rendered": false,
            "render_progress": null, "trouble": null
        })
    }

    fn answer_everything(&self) -> Vec<(String, Value)> {
        let mut asked = Vec::new();

        while let Some(frame) = self.link.change(Session::next_frame) {
            let request: Request = serde_json::from_str(&frame).unwrap();
            let sent: Value = serde_json::from_str(&frame).unwrap();

            let result = match request.method.as_str() {
                "server.info" => json!({
                    "klippy_connected": true,
                    "klippy_state": "ready",
                    "moonraker_version": "v0.9.3",
                    "components": ["file_manager", "webcam", "timelapse", "tiller"]
                }),
                "printer.info" => json!({"state": "ready", "state_message": ""}),
                "printer.objects.list" => json!({"objects": ["print_stats", "extruder"]}),

                "printer.objects.subscribe" => json!({"eventtime": 1.0, "status": {
                    "print_stats": {"filename": "", "state": "standby"},
                    "extruder": {"temperature": 20.0, "target": 0.0}
                }}),

                "machine.timelapse.get_settings" => json!(self.settings.get_value()),

                POST => {
                    let changed = sent["params"].as_object().unwrap().clone();

                    self.settings
                        .update_value(|settings| settings.extend(changed));
                    json!(self.settings.get_value())
                }

                "tiller.timelapse.status" => self.status(),
                "server.webcams.list" => json!({"webcams": []}),
                "server.files.roots" => json!([
                    {"name": "timelapse", "path": "/data/timelapse", "permissions": "rw"}
                ]),

                "server.files.get_directory" => json!({
                    "dirs": [],
                    "files": [
                        {"filename": FILM, "size": 5000, "modified": 1.0, "permissions": "rw"}
                    ],
                    "disk_usage": {"total": 9, "used": 1, "free": 8},
                    "root_info": {"name": "timelapse", "permissions": "rw"}
                }),

                "server.temperature_store" => json!({}),
                "server.gcode_store" => json!({"gcode_store": []}),
                _ => json!("ok"),
            };

            asked.push((request.method.clone(), sent["params"].clone()));
            self.hear(&json!({"jsonrpc": "2.0", "id": request.id, "result": result}));
        }

        asked
    }

    fn hear(&self, message: &Value) {
        self.link.change(|session| {
            session
                .received(since_the_epoch(), &message.to_string())
                .unwrap();
        });
    }
}

#[test]
fn the_switch_turns_with_the_press_and_sends_only_itself() {
    let bench = Bench::open();
    let controls = Controls::new(bench.link);

    controls.press(&bench.choices().switch.turned(true), RwSignal::new(None));

    assert!(bench.choices().switch.is_on());
    assert_eq!(
        bench.answer_everything()[0],
        (POST.to_owned(), json!({"enabled": true}))
    );
}

#[test]
fn a_number_is_sent_as_it_was_typed_and_once() {
    let bench = Bench::open();
    let controls = Controls::new(bench.link);
    let speed: ShownSetting = bench
        .choices()
        .first
        .into_iter()
        .find(|setting| setting.setting == "output_framerate")
        .unwrap();
    let press = |action: Action| controls.press(&action, RwSignal::new(None));

    press(speed.at(24.0));
    press(speed.at(24.0));

    let posted: Vec<_> = bench
        .answer_everything()
        .into_iter()
        .filter(|(method, _)| method == POST)
        .collect();

    assert_eq!(posted, [(POST.to_owned(), json!({"output_framerate": 24}))]);
}

#[test]
fn a_reading_that_changes_nothing_shown_draws_nothing_again() {
    let bench = Bench::open();
    let (head, films) = (bench.head(), bench.films());
    let drawn = StoredValue::new(0);

    let drawing = Memo::new(move |_| {
        head.with(|_| ());
        films.with(|_| ());
        drawn.update_value(|drawn| *drawn += 1);
        drawn.get_value()
    });

    drawing.get_untracked();
    bench.tell(
        "notify_status_update",
        &json!([{"extruder": {"temperature": 210.0}}, 2.0]),
    );
    bench.tell(
        "notify_history_changed",
        &json!([{"action": "finished", "job": {
            "job_id": "1", "filename": "benchy.gcode", "exists": true, "status": "completed",
            "start_time": 1.0, "end_time": 2.0, "print_duration": 1.0, "total_duration": 1.0,
            "filament_used": 1.0, "metadata": {}, "auxiliary_data": [], "user": null
        }}]),
    );

    let read_again: Vec<_> = bench
        .answer_everything()
        .into_iter()
        .map(|(method, _)| method)
        .collect();

    drawing.get_untracked();

    assert_eq!(read_again, ["tiller.timelapse.status"]);
    assert_eq!(drawn.get_value(), 1);

    bench.tell(
        "notify_timelapse_event",
        &json!([{"action": "render", "status": "running", "progress": 40}]),
    );
    drawing.get_untracked();

    assert_eq!(drawn.get_value(), 2);
}

#[test]
fn a_video_that_is_ready_is_told_quietly_on_any_page() {
    let bench = Bench::before_the_page_is_opened();

    bench.tell(
        "notify_timelapse_event",
        &json!([{
            "action": "render", "status": "success", "framecount": "80", "filename": FILM,
            "printfile": "benchy.gcode", "msg": "Rendering Video successful"
        }]),
    );

    assert_eq!(
        bench.link.told_quietly(),
        ["The time-lapse of benchy.gcode is ready"]
    );
}

#[test]
fn a_film_is_measured_from_its_first_bytes_and_shown_with_its_length() {
    let bench = Bench::open();
    let films = bench.films();
    let measuring = Measuring::new(bench.link);
    let due = measuring.follow();

    let mut film_head = vec![0; 12];

    film_head.extend(1000_u32.to_be_bytes());
    film_head.extend(9000_u32.to_be_bytes());

    let mut bytes = 36_u32.to_be_bytes().to_vec();

    bytes.extend(b"moov");
    bytes.extend(28_u32.to_be_bytes());
    bytes.extend(b"mvhd");
    bytes.extend(film_head);

    assert_eq!(films.get_untracked().films[0].length, None);

    measuring.begin(Films::AT_ONCE);

    assert_eq!(
        due.get_untracked(),
        Due::Read {
            address: format!("/server/files/timelapse/{FILM}"),
            part: FilmPart {
                from: 0,
                length: 1024
            }
        }
    );

    measuring.took(Some(&bytes));

    assert_eq!(due.get_untracked(), Due::IsOver);

    measuring.end();

    assert_eq!(
        films.get_untracked().films[0].length.as_deref(),
        Some("9 s")
    );

    measuring.begin(Films::AT_ONCE);

    assert_eq!(due.get_untracked(), Due::Nothing);
}
