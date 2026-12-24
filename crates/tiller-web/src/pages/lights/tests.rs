use serde_json::{Value, json};
use tiller_client::{LightsEdit, LightsKey, Page, QuickLights, Session, SessionOptions, StripCard};
use tiller_protocol::{Request, calls::server::ClientKind};

use super::{card::follow_a_strip, drawing::lights_of, *};
use crate::{browser::since_the_epoch, controls::Controls, pages::view};

const CASE: &str = "neopixel case";
const PREVIEW: &str = "tiller.lights.preview";
const END: &str = "tiller.lights.end_preview";

struct Bench {
    link: Link,
    lights: StoredValue<Value>,
    owner: Owner,
}

fn status() -> Value {
    let look =
        |shows: &str, color: &str| json!({"shows": shows, "color": color, "background": "#000000"});

    json!({
        "now": {"stage": "printing", "progress": 0.5},
        "strips": [{
            "strip": CASE, "name": "case", "kind": "klipper", "is_there": true, "leds": 300,
            "has_white": false, "follows": "print", "held": [], "pixels": ["#0078ff"],
            "parts_beyond_the_end": [], "trouble": null,
            "settings": {"is_used": true, "is_reversed": false, "brightness": 100, "parts": []}
        }],
        "looks": {
            "idle": look("dark", "#000000"), "heating": look("bar", "#ff7800"),
            "printing": look("bar", "#0078ff"), "paused": look("breathe", "#ffb400"),
            "failed": look("blink", "#ff0000"), "done": look("still", "#00ff00")
        },
        "goes_out_after_minutes": 10,
        "scenes": []
    })
}

impl Bench {
    fn open() -> Self {
        let owner = Owner::new();

        owner.set();

        let options = SessionOptions::new("test", "1", ClientKind::Web);
        let bench = Self {
            link: Link::over(Session::new(options)),
            lights: StoredValue::new(status()),
            owner,
        };

        bench
            .link
            .change(|session| session.opened(since_the_epoch()));
        bench.link.read_lights();
        bench.answer_everything();
        bench
    }

    fn card(&self) -> Memo<Option<StripCard>> {
        follow_a_strip(follow_the_lights(self.link), CASE.to_owned())
    }

    fn answer_everything(&self) -> Vec<(String, Value)> {
        let mut asked = Vec::new();

        while let Some(frame) = self.link.change(Session::next_frame) {
            let request: Request = serde_json::from_str(&frame).unwrap();
            let sent: Value = serde_json::from_str(&frame).unwrap();

            let result = match request.method.as_str() {
                "server.info" => json!({
                    "klippy_connected": true, "klippy_state": "ready",
                    "moonraker_version": "v0.9.3", "components": ["tiller"]
                }),
                "printer.info" => json!({"state": "ready", "state_message": ""}),
                "printer.objects.list" => json!({"objects": ["print_stats", "extruder"]}),

                "printer.objects.subscribe" => json!({"eventtime": 1.0, "status": {
                    "print_stats": {"filename": "", "state": "standby"},
                    "extruder": {"temperature": 20.0, "target": 0.0}
                }}),

                "server.temperature_store" => json!({}),
                "server.gcode_store" => json!({"gcode_store": []}),

                PREVIEW => self.following("preview"),
                END => self.following("print"),

                method if method.starts_with("tiller.lights.") => self.lights.get_value(),
                _ => json!("ok"),
            };

            asked.push((request.method.clone(), sent["params"].clone()));
            self.hear(&json!({"jsonrpc": "2.0", "id": request.id, "result": result}));
        }

        asked
    }

    fn following(&self, follows: &str) -> Value {
        self.lights
            .update_value(|lights| lights["strips"][0]["follows"] = json!(follows));
        self.lights.get_value()
    }

    fn asked_for(&self) -> Vec<String> {
        self.answer_everything()
            .into_iter()
            .map(|(method, _)| method)
            .collect()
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
fn a_temperature_works_nothing_out_about_the_lights() {
    let bench = Bench::open();
    let worked_out = StoredValue::new(0);

    let counted = bench.link.follow(Feed::Lights, move |_| {
        worked_out.update_value(|times| *times += 1);
        worked_out.get_value()
    });

    counted.get_untracked();
    bench.hear(&json!({
        "jsonrpc": "2.0", "method": "notify_status_update",
        "params": [{"extruder": {"temperature": 210.0}}, 2.0]
    }));
    counted.get_untracked();

    assert_eq!(worked_out.get_value(), 1);
}

#[test]
fn a_switch_and_a_colour_are_sent_with_one_press() {
    let bench = Bench::open();
    let controls = Controls::new(bench.link);
    let card = bench.card().get_untracked().unwrap();

    controls.press(&card.turned(false), RwSignal::new(None));
    controls.press(&card.typed(0, "#ff8800").unwrap(), RwSignal::new(None));

    let asked = bench.answer_everything();

    assert_eq!(asked[0].0, "tiller.lights.save_strip");
    assert_eq!(asked[0].1["settings"]["is_used"], json!(false));
    assert_eq!(asked[1].0, "tiller.lights.set");
    assert_eq!(asked[1].1["look"]["color"], json!("#ff8800"));
}

#[test]
fn an_edit_draws_the_draft_and_asks_nobody() {
    let bench = Bench::open();
    let desk = follow_the_desk(bench.link);

    bench
        .link
        .open_the_lights(&LightsSubject::Strip(CASE.to_owned()));

    let before = desk.get_untracked().unwrap();

    bench
        .link
        .edit_the_lights(LightsEdit::Put(LightsKey::Brightness, 20.0));

    let after = desk.get_untracked().unwrap();

    assert_ne!(before.pictures, after.pictures);
    assert!(after.is_changed);
    assert_eq!(bench.asked_for(), Vec::<String>::new());
}

#[test]
fn leaving_the_page_ends_the_preview() {
    let bench = Bench::open();
    let page = bench.owner.child();
    let controls = Controls::new(bench.link);

    provide_context(bench.link);
    provide_context(controls);

    let shown = page.with(|| view(Page::Lights));

    bench
        .link
        .open_the_lights(&LightsSubject::Strip(CASE.to_owned()));
    controls.press(
        &follow_the_desk(bench.link)
            .get_untracked()
            .unwrap()
            .preview(),
        RwSignal::new(None),
    );

    assert_eq!(bench.asked_for(), [PREVIEW]);

    drop(shown);
    page.cleanup();

    assert_eq!(bench.asked_for(), [END]);
}

#[test]
fn a_long_strip_is_drawn_inside_the_width_of_a_phone() {
    let bench = Bench::open();
    let picture = bench.card().get_untracked().unwrap().picture.unwrap();

    let drawn = picture.laid_out(296.0);
    let lights = lights_of(&drawn);

    assert_eq!(lights.matches("<rect").count(), 300);
    assert!(drawn.cells.iter().all(|cell| cell.x + drawn.side <= 296.0));
    assert_eq!(drawn.marks, []);
}

#[test]
fn the_dashboard_and_the_navigation_know_of_a_strip_as_soon_as_it_is_there() {
    let bench = Bench::open();
    let quick = bench.link.follow(Feed::Lights, QuickLights::of);
    let is_offered = bench
        .link
        .follow(Feed::Lights, |session| Page::Lights.is_offered(session));

    assert!(quick.get_untracked().is_some());
    assert!(is_offered.get_untracked());

    let mut none = status();

    none["strips"] = json!([]);
    bench.hear(&json!({
        "jsonrpc": "2.0", "method": "notify_tiller_lights_changed", "params": [none]
    }));

    assert_eq!(quick.get_untracked(), None);
    assert!(!is_offered.get_untracked());
}
