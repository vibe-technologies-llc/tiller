use std::time::Duration;

use serde_json::{Value, json};
use tiller_client::{
    Action, CallError, LightsBlank, LightsDeed, LightsDesk, LightsEdit, LightsKey, LightsKnob,
    LightsReason, LightsSubject, Offer, Page, QuickLights, Reason, Session, SessionError,
    SessionOptions, ShownLights, StripCard, Ticket, Tint, Topic,
};
use tiller_protocol::{
    calls::{printer::Acknowledged, server::ClientKind},
    lights::{Look, Rgbw, Shows, Stage},
};

const NOW: Duration = Duration::from_hours(499_475);
const STATUS: &str = "tiller.lights.status";
const SAVE: &str = "tiller.lights.save_strip";
const PREVIEW: &str = "tiller.lights.preview";
const END: &str = "tiller.lights.end_preview";
const CASE: &str = "neopixel case";
const DESK: &str = "wled desk";

struct Bench {
    session: Session,
    now: Duration,
    components: Vec<&'static str>,
    klippy: &'static str,
    job: &'static str,
    lights: Option<Value>,
    refusal: Option<(&'static str, &'static str)>,
    asked: Vec<(String, Value)>,
}

fn look(shows: &str, color: &str) -> Value {
    json!({"shows": shows, "color": color, "background": "#000000"})
}

fn strip(id: &str, name: &str, kind: &str, leds: u32) -> Value {
    json!({
        "strip": id, "name": name, "kind": kind, "is_there": true, "leds": leds,
        "has_white": false, "follows": "print", "held": [], "pixels": ["#0078ff"],
        "parts_beyond_the_end": [], "trouble": null,
        "settings": {"is_used": true, "is_reversed": false, "brightness": 100, "parts": []}
    })
}

fn all_lights() -> Value {
    let dark = look("dark", "#000000");

    json!({
        "now": {"stage": "printing", "progress": 0.5},
        "strips": [strip(CASE, "case", "klipper", 20), strip(DESK, "desk", "wled", 300)],
        "looks": {
            "idle": dark, "heating": look("bar", "#ff7800"), "printing": look("bar", "#0078ff"),
            "paused": look("breathe", "#ffb400"), "failed": look("blink", "#ff0000"),
            "done": look("still", "#00ff00")
        },
        "goes_out_after_minutes": 10,
        "scenes": [{"name": "Evening", "looks": [
            {"strip": CASE, "part": null, "look": look("still", "#ff8000")}
        ]}]
    })
}

impl Bench {
    fn new() -> Self {
        Self::with(SessionOptions::new("test", "1", ClientKind::Other))
    }

    fn with(options: SessionOptions) -> Self {
        Self {
            session: Session::new(options),
            now: NOW,
            components: vec!["tiller"],
            klippy: "ready",
            job: "standby",
            lights: Some(all_lights()),
            refusal: None,
            asked: Vec::new(),
        }
    }

    fn having(mut self, change: impl FnOnce(&mut Value)) -> Self {
        change(self.lights.as_mut().unwrap());
        self
    }

    fn open(mut self) -> Self {
        self.session.opened(self.now);
        self.session.read_lights();
        self.converse();
        self
    }

    fn editing(mut self, subject: &LightsSubject) -> Self {
        self.session.open_the_lights(subject);
        self.converse();
        self
    }

    fn converse(&mut self) {
        while let Some(frame) = self.session.next_frame() {
            let request: Value = serde_json::from_str(&frame).unwrap();
            let method = request["method"].as_str().unwrap().to_owned();

            let mut answer = self.answer(&method, &request["params"]);

            answer["jsonrpc"] = json!("2.0");
            answer["id"] = request["id"].clone();

            self.asked.push((method, request["params"].clone()));
            self.session
                .received(self.now, &answer.to_string())
                .unwrap();
        }
    }

    fn answer(&mut self, method: &str, params: &Value) -> Value {
        if let Some((_, words)) = self.refusal.filter(|(refused, _)| *refused == method) {
            return json!({"error": {"code": 400, "message": words}});
        }

        let result = match method {
            "server.info" => json!({
                "klippy_connected": true, "klippy_state": self.klippy,
                "moonraker_version": "v0.9.3", "components": self.components
            }),
            "printer.info" => json!({"state": self.klippy, "state_message": ""}),
            "printer.objects.list" => json!({"objects": ["print_stats", "webhooks"]}),
            "printer.objects.subscribe" => json!({"eventtime": 1.0, "status": {
                "webhooks": {"state": self.klippy, "state_message": ""},
                "print_stats": {"state": self.job, "filename": "benchy.gcode"}
            }}),
            "server.gcode_store" => json!({"gcode_store": []}),
            "server.temperature_store" => json!({}),
            _ => match self.lights_after(method, params) {
                Some(lights) => lights,

                None => {
                    return json!({"error": {"code": -32601, "message": "Method not found"}});
                }
            },
        };

        json!({"result": result})
    }

    fn lights_after(&mut self, method: &str, params: &Value) -> Option<Value> {
        method.strip_prefix("tiller.lights.")?;

        let lights = self.lights.as_mut()?;

        if let Some(strip) = lights["strips"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|strip| strip["strip"] == params["strip"])
        {
            match method {
                PREVIEW => strip["follows"] = json!("preview"),
                END => strip["follows"] = json!("print"),
                "tiller.lights.save_strip" => strip["settings"] = params["settings"].clone(),

                "tiller.lights.set" => {
                    strip["follows"] = json!("person");
                    strip["held"] = json!([{"part": params["part"], "look": params["look"]}]);
                }

                "tiller.lights.release" => {
                    strip["follows"] = json!("print");
                    strip["held"] = json!([]);
                }

                _ => {}
            }
        }

        if method == "tiller.lights.delete_scene" {
            lights["scenes"]
                .as_array_mut()
                .unwrap()
                .retain(|scene| scene["name"] != params["name"]);
        }

        Some(lights.clone())
    }

    fn follows(&mut self, strip: usize, follows: &str) {
        self.lights.as_mut().unwrap()["strips"][strip]["follows"] = json!(follows);
    }

    fn hear(&mut self) {
        let told = json!({
            "jsonrpc": "2.0", "method": "notify_tiller_lights_changed", "params": [self.lights]
        });

        self.session.received(self.now, &told.to_string()).unwrap();
        self.converse();
    }

    fn wait(&mut self, seconds: u64) {
        self.now += Duration::from_secs(seconds);
        self.session.tick(self.now);
        self.converse();
    }

    fn press(&mut self, action: impl Into<Action>) {
        self.session.press(self.now, &action.into(), None).unwrap();
        self.converse();
    }

    fn press_before_the_answer(&mut self, action: impl Into<Action>) -> Ticket<Acknowledged> {
        let action = action.into();
        let agreed_to = self.session.offer(&action).question().cloned();

        self.session
            .press(self.now, &action, agreed_to.as_ref())
            .unwrap()
    }

    fn sent(&mut self) -> Vec<Value> {
        std::iter::from_fn(|| self.session.next_frame())
            .map(|frame| serde_json::from_str(&frame).unwrap())
            .collect()
    }

    fn answer_with(&mut self, request: &Value, lights: &Value) {
        let answer = json!({"jsonrpc": "2.0", "id": request["id"], "result": lights});

        self.session
            .received(self.now, &answer.to_string())
            .unwrap();
    }

    fn edit(&mut self, edit: LightsEdit) {
        self.session.edit_the_lights(edit);
        self.converse();
    }

    fn times_asked(&self, method: &str) -> usize {
        self.asked
            .iter()
            .filter(|(asked, _)| asked == method)
            .count()
    }

    fn last_sent(&self, method: &str) -> &Value {
        &self
            .asked
            .iter()
            .rfind(|(asked, _)| asked == method)
            .unwrap()
            .1
    }

    fn shown(&self) -> ShownLights {
        ShownLights::of(&self.session).unwrap()
    }

    fn card(&self, at: usize) -> StripCard {
        self.shown().strips[at].clone()
    }

    fn desk(&self) -> LightsDesk {
        LightsDesk::of(&self.session).unwrap()
    }
}

fn on_the_case() -> LightsSubject {
    LightsSubject::Strip(CASE.to_owned())
}

#[test]
fn every_strip_has_a_switch_before_anything_is_set_up() {
    let mut bench = Bench::new()
        .having(|lights| {
            lights["strips"][0]["settings"]["is_used"] = json!(false);
            lights["strips"][0]["follows"] = json!("nothing");
        })
        .open();

    let card = bench.card(0);

    assert_eq!(card.name, "case");
    assert_eq!(card.about, "On the printer's board, 20 lights");
    assert!(!card.is_used);
    assert_eq!(card.turn_refused, None);
    assert!(card.press_refused.is_some());

    bench.press(card.turned(true));

    assert!(bench.card(0).is_used);
    assert_eq!(
        bench.last_sent("tiller.lights.save_strip")["settings"]["is_used"],
        json!(true)
    );
}

#[test]
fn a_strip_is_switched_also_while_klipper_is_not_ready() {
    let mut bench = Bench::new().having(|lights| {
        lights["strips"][0]["is_there"] = json!(false);
    });

    bench.klippy = "shutdown";

    let bench = bench.open();
    let card = bench.card(0);

    assert_eq!(card.turn_refused, None);
    assert_eq!(card.forget, None);
    assert_eq!(
        card.troubles,
        ["Klipper is not ready. The strip gets its colours once it is."]
    );
}

#[test]
fn a_chosen_colour_stays_until_the_strip_follows_the_print_again() {
    let mut bench = Bench::new().open();
    let red = Tint::ALL[0];

    assert_eq!(bench.card(0).follow, None);

    bench.press(bench.card(0).tinted(0, red));

    let card = bench.card(0);
    let follow = card.follow.clone().unwrap();

    assert!(
        card.says.contains("or the next print begins"),
        "{}",
        card.says
    );
    assert_eq!(follow.label(), "Follow the print again");

    bench.press(follow);

    assert_eq!(bench.card(0).says, "Follows the print.");
    assert_eq!(bench.card(0).follow, None);
}

#[test]
fn a_strip_on_the_board_that_waits_for_the_heat_says_so() {
    let waits = "While the printer waits for a temperature";
    let mut bench = Bench::new()
        .having(|lights| lights["now"] = json!({"stage": "heating", "progress": 0.5}))
        .open();

    for strip in [0, 1] {
        bench.press(bench.card(strip).tinted(0, Tint::Purple));
    }

    let (case, desk) = (bench.card(0), bench.card(1));

    assert!(case.says.contains(waits), "{}", case.says);
    assert!(!desk.says.contains(waits), "{}", desk.says);
}

#[test]
fn one_part_of_a_strip_is_lit_by_its_name() {
    let mut bench = Bench::new()
        .having(|lights| {
            lights["strips"][0]["settings"]["parts"] = json!([
                {"name": "logo", "first": 1, "last": 4, "is_reversed": false, "brightness": 100}
            ]);
        })
        .open();

    let card = bench.card(0);

    assert_eq!(card.targets[1].label, "logo");

    bench.press(card.typed(1, "#102030").unwrap());

    let sent = bench.last_sent("tiller.lights.set");

    assert_eq!(sent["part"], json!("logo"));
    assert_eq!(sent["look"]["color"], json!("#102030"));
    assert!(card.typed(1, "blue-ish").is_err());
}

#[test]
fn white_is_a_channel_only_where_the_strip_has_one() {
    let bench = Bench::new()
        .having(|lights| lights["strips"][1]["has_white"] = json!(true))
        .open();

    assert!(bench.card(0).typed(0, "#10203040").is_err());
    assert!(bench.card(1).typed(0, "#10203040").is_ok());
}

#[test]
fn a_light_changed_by_a_macro_says_so_and_how_long_it_stays() {
    let mut bench = Bench::new().open();

    bench.follows(0, "outside");
    bench.follows(1, "outside");
    bench.hear();

    let [case, desk] = [bench.card(0), bench.card(1)];

    assert!(case.says.starts_with("A macro"), "{}", case.says);
    assert!(desk.says.starts_with("WLED's own app"), "{}", desk.says);
    assert!(case.says.contains("next stage"));
    assert!(case.follow.is_some());
}

#[test]
fn trouble_a_strip_that_is_gone_and_parts_beyond_its_end_are_told() {
    let bench = Bench::new()
        .having(|lights| {
            lights["strips"][0]["is_there"] = json!(false);
            lights["strips"][0]["leds"] = json!(null);
            lights["strips"][0]["parts_beyond_the_end"] = json!(["logo"]);
            lights["strips"][1]["is_there"] = json!(false);
            lights["strips"][1]["trouble"] = json!("the WLED does not answer");
        })
        .open();
    let [case, desk] = [bench.card(0), bench.card(1)];

    assert!(case.troubles[0].contains("does not have this strip any more"));
    assert!(case.troubles[1].contains("logo"));
    assert!(case.forget.is_some());
    assert_eq!(desk.troubles, ["The WLED does not answer."]);
    assert_eq!(desk.forget, None);
}

#[test]
fn forgetting_a_strip_and_deleting_a_scene_ask_first_and_name_it() {
    let bench = Bench::new()
        .having(|lights| {
            lights["strips"][0]["is_there"] = json!(false);
            lights["strips"][0]["leds"] = json!(null);
        })
        .open();
    let asks = |action: &Action| match bench.session.offer(action) {
        Offer::Ask(question) => question.title,
        other => panic!("{other:?}"),
    };

    assert_eq!(asks(&bench.card(0).forget.unwrap()), "Forget case?");
    assert_eq!(
        asks(&bench.shown().scenes[0].delete),
        "Delete the scene Evening?"
    );
}

#[test]
fn nothing_about_lights_is_refused_because_a_print_runs() {
    let mut bench = Bench::new();

    bench.job = "printing";

    let mut bench = bench.open();

    bench.press(bench.card(0).turned(false));
    bench.press(bench.card(1).tinted(0, Tint::ALL[0]));
    bench.press(bench.shown().scenes[0].apply.clone());

    let mut bench = bench.editing(&LightsSubject::Stages);

    bench.press(LightsDeed::Preview);

    assert!(bench.desk().is_previewed);
}

#[test]
fn an_edit_is_kept_only_when_a_person_says_so() {
    let mut bench = Bench::new().open().editing(&on_the_case());

    bench.edit(LightsEdit::Put(LightsKey::Brightness, 40.0));

    assert_eq!(bench.times_asked("tiller.lights.save_strip"), 0);
    assert!(bench.desk().is_changed);

    bench.press(LightsDeed::Keep);

    assert_eq!(
        bench.last_sent("tiller.lights.save_strip")["settings"]["brightness"],
        json!(40)
    );
    assert_eq!(LightsDesk::of(&bench.session), None);
}

#[test]
fn a_refused_draft_stays_open_with_what_was_changed() {
    let mut bench = Bench::new();

    bench.refusal = Some(("tiller.lights.save_strip", "the disk is full"));

    let mut bench = bench.open().editing(&on_the_case());

    bench.edit(LightsEdit::Put(LightsKey::Brightness, 40.0));
    bench.press(LightsDeed::Keep);

    assert!(bench.desk().is_changed);
    assert_eq!(bench.session.offer(&LightsDeed::Keep.into()), Offer::Ready);
}

#[test]
fn a_strip_is_divided_without_two_parts_on_one_light() {
    let mut bench = Bench::new().open().editing(&on_the_case());

    assert_eq!(bench.desk().groups, []);

    bench.edit(LightsEdit::Add);
    bench.edit(LightsEdit::Put(LightsKey::PartLast, 5.0));
    bench.edit(LightsEdit::Add);

    let desk = bench.desk();
    let rows = desk.items.unwrap().rows;

    assert_eq!(rows.len(), 2);
    assert_eq!(rows[1].note, "lights 6 to 20");
    assert_eq!(desk.problem, None);

    bench.edit(LightsEdit::Put(LightsKey::PartFirst, 3.0));

    assert!(bench.desk().problem.is_some());
    assert!(matches!(
        bench.session.offer(&LightsDeed::Keep.into()),
        Offer::Refused(Reason::Lights(LightsReason::Unfit(_)))
    ));
}

#[test]
fn a_draft_is_drawn_without_asking_the_server() {
    let mut bench = Bench::new().open().editing(&LightsSubject::Stages);

    let asked = bench.asked.len();
    let before = bench.desk().pictures;

    bench.edit(LightsEdit::Progress(100.0));

    assert_ne!(bench.desk().pictures, before);
    assert_eq!(bench.desk().pictures.len(), 2);
    assert_eq!(bench.asked.len(), asked);
}

#[test]
fn a_preview_shows_the_picked_stage_and_follows_the_edits() {
    let mut bench = Bench::new().open().editing(&on_the_case());

    bench.edit(LightsEdit::Stage(Stage::Heating));
    bench.edit(LightsEdit::Progress(25.0));
    bench.press(LightsDeed::Preview);

    let sent = bench.last_sent(PREVIEW);

    assert_eq!(sent["stage"], json!("heating"));
    assert_eq!(sent["progress"], json!(0.25));

    bench.edit(LightsEdit::Put(LightsKey::Brightness, 40.0));
    bench.edit(LightsEdit::Add);
    bench.edit(LightsEdit::Write(LightsKey::PartName, "logo".to_owned()));

    assert_eq!(bench.times_asked(PREVIEW), 3);
    assert!(bench.desk().news.contains("20 seconds"));
}

#[test]
fn pressing_again_and_leaving_the_page_and_closing_end_the_preview() {
    let ways: [fn(&mut Bench); 3] = [
        |bench| bench.press(bench.desk().preview()),
        |bench| bench.session.leave_the_lights(),
        |bench| bench.session.close_the_lights(),
    ];

    for end in ways {
        let mut bench = Bench::new().open().editing(&on_the_case());

        bench.press(bench.desk().preview());

        assert!(bench.desk().is_previewed);

        end(&mut bench);
        bench.converse();

        assert_eq!(bench.times_asked(END), 1);
        assert_eq!(bench.last_sent(END)["strip"], json!(CASE));
        assert!(!LightsDesk::of(&bench.session).is_some_and(|desk| desk.is_previewed));
    }
}

#[test]
fn a_preview_that_runs_out_is_said_to_have_ended() {
    let mut bench = Bench::new().open().editing(&on_the_case());

    bench.press(LightsDeed::Preview);
    bench.follows(0, "print");
    bench.wait(21);

    let desk = bench.desk();

    assert!(!desk.is_previewed);
    assert_eq!(desk.news, "The preview ended by itself after 20 seconds.");
}

#[test]
fn a_preview_something_else_took_over_is_not_claimed() {
    let mut bench = Bench::new().open().editing(&on_the_case());

    bench.press(LightsDeed::Preview);
    bench.follows(0, "outside");
    bench.wait(2);
    bench.hear();

    assert!(!bench.desk().is_previewed);
    assert!(bench.desk().news.contains("something else"));
}

#[test]
fn a_preview_found_over_by_reading_again_is_told_as_a_change() {
    let mut bench = Bench::new().open().editing(&on_the_case());

    bench.press(LightsDeed::Preview);
    bench.follows(0, "outside");

    let told = json!({
        "jsonrpc": "2.0", "method": "notify_tiller_lights_changed", "params": [bench.lights]
    });

    bench
        .session
        .received(bench.now, &told.to_string())
        .unwrap();
    bench.session.take_changes();
    bench.converse();

    assert!(bench.session.take_changes().topics.contains(&Topic::Lights));
    assert!(!bench.desk().is_previewed);
}

#[test]
fn a_late_word_from_before_the_preview_does_not_end_it() {
    let mut bench = Bench::new().open().editing(&on_the_case());

    let before = bench.lights.clone();

    bench.press(LightsDeed::Preview);

    let now = std::mem::replace(&mut bench.lights, before);
    let told = json!({
        "jsonrpc": "2.0", "method": "notify_tiller_lights_changed", "params": [bench.lights]
    });

    bench.lights = now;
    bench
        .session
        .received(bench.now, &told.to_string())
        .unwrap();
    bench.converse();

    assert!(bench.desk().is_previewed);
}

#[test]
fn a_lost_link_ends_the_preview_and_keeps_the_draft() {
    let mut bench = Bench::new().open().editing(&on_the_case());

    bench.edit(LightsEdit::Put(LightsKey::Brightness, 40.0));
    bench.press(LightsDeed::Preview);
    bench.session.closed();

    let desk = bench.desk();

    assert!(!desk.is_previewed);
    assert!(desk.is_changed);
    assert!(desk.news.contains("connection was lost"), "{}", desk.news);

    let previews = bench.times_asked(PREVIEW);
    let bench = bench.open();

    assert_eq!(bench.times_asked(PREVIEW), previews);
    assert!(bench.desk().is_changed);
}

#[test]
fn a_refused_preview_is_told_in_the_words_of_the_server() {
    let mut bench = Bench::new();

    bench.refusal = Some((PREVIEW, "the strip is busy"));

    let mut bench = bench.open().editing(&on_the_case());

    bench.press(LightsDeed::Preview);

    assert!(!bench.desk().is_previewed);
    assert!(bench.desk().news.contains("the strip is busy"));
}

#[test]
fn a_new_scene_needs_a_name_and_is_kept_with_its_looks() {
    let mut bench = Bench::new().open().editing(&LightsSubject::Scene(None));

    assert_eq!(bench.desk().problem, None);
    assert!(!bench.session.offer(&LightsDeed::Keep.into()).is_offered());

    bench.edit(LightsEdit::Write(
        LightsKey::SceneName,
        " Night ".to_owned(),
    ));
    bench.edit(LightsEdit::Paint(LightsKey::Colour, Rgbw::rgb(1, 2, 3)));
    bench.edit(LightsEdit::Pick(1));
    bench.edit(LightsEdit::Turn(LightsKey::InTheScene, false));
    bench.press(LightsDeed::Keep);

    let sent = bench.last_sent("tiller.lights.save_scene");

    assert_eq!(sent["scene"]["name"], json!("Night"));
    assert_eq!(sent["scene"]["looks"].as_array().unwrap().len(), 1);
    assert_eq!(sent["scene"]["looks"][0]["look"]["color"], json!("#010203"));
}

#[test]
fn a_half_typed_colour_stays_as_typed_and_is_not_kept() {
    let mut bench = Bench::new().open().editing(&LightsSubject::Stages);

    bench.edit(LightsEdit::Write(LightsKey::Colour, "#12".to_owned()));

    let desk = bench.desk();
    let typed =
        desk.groups[0]
            .settings
            .iter()
            .find_map(|setting| match (&setting.key, &setting.knob) {
                (LightsKey::Colour, LightsKnob::Colour(knob)) => Some(knob.typed.text.clone()),
                _ => None,
            });

    assert_eq!(typed.unwrap(), "#12");
    assert!(desk.problem.is_some());

    bench.edit(LightsEdit::Write(LightsKey::Colour, "#123456".to_owned()));

    assert_eq!(bench.desk().problem, None);
}

#[test]
fn a_change_from_another_app_is_told_while_a_draft_is_open() {
    let mut bench = Bench::new().open().editing(&LightsSubject::Stages);

    bench.lights.as_mut().unwrap()["goes_out_after_minutes"] = json!(45);
    bench.hear();

    assert!(bench.desk().news.starts_with("Somebody else"));
}

#[test]
fn a_stock_moonraker_and_an_older_tillerd_have_no_lights() {
    let mut stock = Bench::new();

    stock.components = vec!["history"];

    let stock = stock.open();

    let mut older = Bench::new();

    older.lights = None;

    let older = older.open();

    for bench in [&stock, &older] {
        let blank = LightsBlank::of(&bench.session).unwrap();

        assert_eq!(blank.title, "This server drives no lights");
        assert!(!Page::Lights.is_offered(&bench.session));
        assert_eq!(QuickLights::of(&bench.session), None);
    }

    assert_eq!(stock.times_asked(STATUS), 0);
}

#[test]
fn a_server_without_a_strip_says_what_would_put_one_there() {
    let bench = Bench::new()
        .having(|lights| lights["strips"] = json!([]))
        .open();

    assert!(!Page::Lights.is_offered(&bench.session));
    assert!(
        LightsBlank::of(&bench.session)
            .unwrap()
            .words
            .contains("[neopixel]")
    );
}

#[test]
fn a_session_that_only_looks_over_a_printer_never_asks_for_its_lights() {
    let options = SessionOptions {
        overview_only: true,
        ..SessionOptions::new("test", "1", ClientKind::Other)
    };
    let mut bench = Bench::with(options).open();

    bench.hear();
    bench.session.look_at_the_lights_again();
    bench.wait(60);

    assert_eq!(bench.times_asked(STATUS), 0);
    assert!(!bench.session.lights().has_strips());
}

#[test]
fn the_quick_lights_switch_and_let_follow() {
    let mut bench = Bench::new().open();

    let quick = QuickLights::of(&bench.session).unwrap();

    assert_eq!(quick.strips.len(), 2);
    assert_eq!(quick.scenes[0].name, "Evening");

    bench.follows(1, "outside");
    bench.hear();

    let quick = QuickLights::of(&bench.session).unwrap();

    assert!(quick.strips[1].follow.is_some());

    bench.press(quick.strips[1].turned(false));

    assert_eq!(
        bench.last_sent("tiller.lights.save_strip")["strip"],
        json!(DESK)
    );
}

#[test]
fn a_press_drops_the_preview_that_would_hide_it() {
    let mut bench = Bench::new().open().editing(&on_the_case());

    bench.press(LightsDeed::Preview);
    bench.press(LightsDeed::Show {
        strip: CASE.to_owned(),
        part: None,
        look: Look::in_one_colour(Shows::Still, Rgbw::rgb(9, 9, 9)),
    });

    let order = bench
        .asked
        .iter()
        .filter(|(method, _)| method == END || method == "tiller.lights.set")
        .map(|(method, _)| method.as_str())
        .collect::<Vec<_>>();

    assert_eq!(order, [END, "tiller.lights.set"]);
    assert_eq!(
        bench.card(0).follow.map(|follow| follow.label()).as_deref(),
        Some(LightsDeed::FOLLOW)
    );
}

#[test]
fn nothing_is_pressed_before_the_lights_are_read() {
    let mut session = Session::new(SessionOptions::new("test", "1", ClientKind::Other));

    session.opened(NOW);

    assert!(matches!(
        session.press(NOW, &LightsDeed::Keep.into(), None),
        Err(SessionError::NotOffered(_))
    ));
}

fn methods_of(requests: &[Value]) -> Vec<&str> {
    requests
        .iter()
        .map(|request| request["method"].as_str().unwrap())
        .collect()
}

fn turned(is_on: bool) -> LightsDeed {
    LightsDeed::Turn {
        strip: CASE.to_owned(),
        is_on,
    }
}

fn dimmed_on_the_case() -> Bench {
    let mut bench = Bench::new().open().editing(&on_the_case());

    bench.edit(LightsEdit::Put(LightsKey::Brightness, 40.0));
    bench
}

#[test]
fn a_switch_pressed_right_after_keep_leaves_what_was_kept() {
    let mut bench = dimmed_on_the_case();

    bench.press_before_the_answer(LightsDeed::Keep);
    bench.press_before_the_answer(turned(false));
    bench.converse();

    let kept = &bench.last_sent(SAVE)["settings"];

    assert_eq!(bench.times_asked(SAVE), 2);
    assert_eq!(kept["brightness"], json!(40));
    assert_eq!(kept["is_used"], json!(false));
}

#[test]
fn a_draft_kept_right_after_the_switch_leaves_the_switch() {
    let mut bench = dimmed_on_the_case();

    bench.press_before_the_answer(turned(false));
    bench.press_before_the_answer(LightsDeed::Keep);
    bench.converse();

    let kept = &bench.last_sent(SAVE)["settings"];

    assert_eq!(kept["brightness"], json!(40));
    assert_eq!(kept["is_used"], json!(false));
}

#[test]
fn a_waiting_draft_is_kept_as_it_was_whatever_is_opened_meanwhile() {
    let mut bench = dimmed_on_the_case();

    bench.press_before_the_answer(turned(false));
    bench.press_before_the_answer(LightsDeed::Keep);
    bench.session.close_the_lights();
    bench
        .session
        .open_the_lights(&LightsSubject::Strip(DESK.to_owned()));
    bench
        .session
        .edit_the_lights(LightsEdit::Put(LightsKey::Brightness, 70.0));
    bench.converse();

    let kept = bench.last_sent(SAVE);

    assert_eq!(kept["strip"], json!(CASE));
    assert_eq!(kept["settings"]["brightness"], json!(40));
    assert!(bench.desk().title.contains("desk"));
    assert!(bench.desk().is_changed);
}

#[test]
fn one_press_on_the_lights_is_on_its_way_at_a_time_and_in_order() {
    let mut bench = Bench::new().open();
    let set = "tiller.lights.set";
    let release = "tiller.lights.release";

    bench.press(bench.card(0).tinted(0, Tint::Purple));
    bench.asked.clear();
    bench.press_before_the_answer(bench.card(1).tinted(0, Tint::Purple));
    bench.press_before_the_answer(bench.card(0).follow.unwrap());

    let first = bench.sent();

    assert_eq!(methods_of(&first), [set]);

    let lights = bench.answer(set, &first[0]["params"])["result"].clone();

    bench.answer_with(&first[0], &lights);

    assert_eq!(methods_of(&bench.sent()), [release]);
}

#[test]
fn a_refused_draft_does_not_hold_up_what_waits_behind_it() {
    let mut bench = Bench::new().open().editing(&LightsSubject::Stages);

    bench.edit(LightsEdit::Put(LightsKey::GoesOutAfter, 30.0));

    let keep = bench.press_before_the_answer(LightsDeed::Keep);

    bench.press_before_the_answer(turned(false));

    let first = bench.sent();

    assert_eq!(methods_of(&first), ["tiller.lights.save_looks"]);

    let refusal = json!({
        "jsonrpc": "2.0", "id": first[0]["id"],
        "error": {"code": 400, "message": "the disk is full"}
    });

    bench
        .session
        .received(bench.now, &refusal.to_string())
        .unwrap();
    bench.converse();

    assert!(matches!(keep.outcome(), Some(Err(CallError::Refused(_)))));
    assert!(bench.desk().is_changed);
    assert_eq!(bench.last_sent(SAVE)["settings"]["is_used"], json!(false));
}

#[test]
fn what_waits_is_checked_again_before_it_is_sent() {
    let mut bench = Bench::new().open();
    let scene = || "Evening".to_owned();

    bench.press_before_the_answer(LightsDeed::DeleteScene { scene: scene() });

    let apply = bench.press_before_the_answer(LightsDeed::Apply { scene: scene() });

    bench.converse();

    assert!(matches!(apply.outcome(), Some(Err(CallError::Refused(_)))));
    assert_eq!(bench.times_asked("tiller.lights.apply_scene"), 0);
}

#[test]
fn what_waits_when_the_link_is_lost_is_never_sent() {
    let mut bench = dimmed_on_the_case();

    let keep = bench.press_before_the_answer(LightsDeed::Keep);
    let turn = bench.press_before_the_answer(turned(false));

    assert_eq!(methods_of(&bench.sent()), [SAVE]);

    bench.session.closed();

    for lost in [keep, turn] {
        assert!(matches!(lost.outcome(), Some(Err(CallError::Lost))));
    }

    bench.session.opened(bench.now);
    bench.converse();

    assert_eq!(bench.times_asked(SAVE), 0);
    assert!(bench.desk().is_changed);
    assert_eq!(bench.session.offer(&LightsDeed::Keep.into()), Offer::Ready);
}

#[test]
fn a_reading_from_before_a_press_does_not_bring_back_what_was() {
    let mut bench = dimmed_on_the_case();

    let before = bench.lights.clone().unwrap();

    bench.session.look_at_the_lights_again();

    let reading = bench.sent();

    bench.press(LightsDeed::Keep);
    bench.answer_with(&reading[0], &before);
    bench.press(turned(false));

    assert_eq!(bench.last_sent(SAVE)["settings"]["brightness"], json!(40));
}

#[test]
fn the_late_end_of_a_preview_does_not_bring_back_what_was() {
    let mut bench = dimmed_on_the_case();

    let before = bench.lights.clone().unwrap();

    bench.press(LightsDeed::Preview);
    bench.press_before_the_answer(LightsDeed::Keep);

    let sent = bench.sent();

    assert_eq!(methods_of(&sent), [END, SAVE]);

    let kept = bench.answer(SAVE, &sent[1]["params"])["result"].clone();

    bench.answer_with(&sent[1], &kept);
    bench.answer_with(&sent[0], &before);
    bench.press(turned(false));

    assert_eq!(bench.last_sent(SAVE)["settings"]["brightness"], json!(40));
}
