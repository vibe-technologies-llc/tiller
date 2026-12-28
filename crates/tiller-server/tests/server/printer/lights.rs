use std::{sync::Arc, time::Duration};

use serde_json::{Map, Value, json};
use tempfile::TempDir;
use tiller_config::WledSection;
use tiller_machine::Machine;
use tiller_protocol::{
    KlippyState,
    calls::{
        lights::{LightsStatus, StripFollows, StripNow},
        wled::WledStrips,
    },
    lights::{Rgbw, Stage, StageLooks},
    objects::JobState,
};
use tiller_server::{Host, LightLimits, Limits, WayOut};
use tiller_sim::Arrival;
use tiller_store::{Bounds, Store};
use tokio::time::{sleep, timeout};
use tokio_rustls::rustls::RootCertStore;

use crate::printer::{
    bench::{Bench, Client, PATIENCE, SCRIPT},
    pretend_wled::PretendWled,
};

const ON_PINS: &str = "neopixel toolhead";
const ON_WLED: &str = "wled case";
const CHANGED: &str = "notify_tiller_lights_changed";
const LONG_ENOUGH_TO_SEE_NOTHING: Duration = Duration::from_millis(250);
const PRINT: &str = "G1 X100 E10 F300\nG1 X0 E20\nG1 X100 E30\nG1 X0 E40\n";
const BAR: u8 = 98;
const RED: Rgbw = Rgbw::rgb(255, 0, 0);

struct Lit {
    bench: Bench,
    wled: PretendWled,
    client: Client,
}

fn quick() -> LightLimits {
    LightLimits {
        rest_in_a_print: Duration::from_millis(20),
        rest_after_a_press: Duration::from_millis(10),
        rest_while_idle: Duration::from_millis(5),
        klipper_shows_within: Duration::from_millis(100),
        wled_answer: Duration::from_millis(300),
        wled_again_after: Duration::from_millis(20),
        wled_again_after_at_most: Duration::from_millis(100),
        look_at_a_wled_every: Duration::from_millis(50),
        told_every: Duration::from_millis(5),
        ..LightLimits::default()
    }
}

fn section_of(wled: &PretendWled) -> WledSection {
    serde_json::from_value(json!({"address": wled.address.to_string()})).unwrap()
}

fn still(colour: Rgbw) -> Value {
    json!({"shows": "still", "color": colour.to_string()})
}

fn follows_the_print() -> Value {
    json!({"is_used": true})
}

async fn bench_with_wleds<const WLEDS: usize>(
    folder: TempDir,
    limits: LightLimits,
    sections: [(&str, WledSection); WLEDS],
) -> Bench {
    let host = Host::new(Machine::absent()).with_way_out(WayOut::Only {
        address: "127.0.0.1:1".parse().unwrap(),
        authorities: Arc::new(RootCertStore::empty()),
    });

    Bench::start_in(
        folder,
        host,
        |config| {
            for (name, section) in sections {
                config.wled.insert(name.to_owned(), section);
            }
        },
        Arrival::Ready,
        Limits {
            lights: limits,
            ..Limits::default()
        },
    )
    .await
}

impl Lit {
    async fn start(limits: LightLimits) -> Self {
        Self::start_in(tempfile::tempdir().unwrap(), limits).await
    }

    async fn start_in(folder: TempDir, limits: LightLimits) -> Self {
        let wled = PretendWled::start(4);
        let bench = bench_with_wleds(folder, limits, [("case", section_of(&wled))]).await;

        bench.reaches(KlippyState::Ready).await;

        let client = bench.connect().await;
        let mut lit = Self {
            bench,
            wled,
            client,
        };

        lit.sees("both strips", |status| {
            let known = |strip: &&StripNow| strip.leds.is_some();

            status.strips.iter().filter(known).count() == 2
        })
        .await;

        lit
    }

    async fn with_both_used(limits: LightLimits) -> Self {
        let mut lit = Self::start(limits).await;

        for strip in [ON_PINS, ON_WLED] {
            lit.save(strip, follows_the_print()).await;
        }

        lit.wled
            .shows("nothing", |state| state["on"] == false)
            .await;
        lit
    }

    async fn ask(&mut self, method: &str, params: Value) -> LightsStatus {
        let reply = self.client.ask(method, params).await.unwrap();

        serde_json::from_value(reply).unwrap()
    }

    async fn refuses(&mut self, method: &str, params: Value) -> String {
        self.client.ask(method, params).await.unwrap_err().1
    }

    async fn status(&mut self) -> LightsStatus {
        self.ask("tiller.lights.status", json!({})).await
    }

    async fn strip(&mut self, id: &str) -> StripNow {
        let status = self.status().await;

        status
            .strips
            .into_iter()
            .find(|strip| strip.strip == id)
            .unwrap()
    }

    async fn save(&mut self, strip: &str, settings: Value) -> LightsStatus {
        self.ask(
            "tiller.lights.save_strip",
            json!({"strip": strip, "settings": settings}),
        )
        .await
    }

    async fn sees(&mut self, what: &str, holds: impl Fn(&LightsStatus) -> bool) -> LightsStatus {
        let deadline = tokio::time::Instant::now() + PATIENCE;

        loop {
            let status = self.status().await;

            if holds(&status) {
                return status;
            }

            assert!(
                tokio::time::Instant::now() < deadline,
                "it never told {what}: {status:#?}"
            );

            sleep(Duration::from_millis(10)).await;
        }
    }

    async fn follows(&mut self, id: &str, follows: StripFollows) {
        self.sees(&format!("{id} {follows:?}"), |status| {
            status
                .strips
                .iter()
                .any(|strip| strip.strip == id && strip.follows == follows)
        })
        .await;
    }

    fn lit_on_pins(&self) -> Vec<Rgbw> {
        let status = self.bench.simulator.status();

        serde_json::from_value::<Vec<[f64; 4]>>(status.raw(ON_PINS).unwrap()["color_data"].clone())
            .unwrap()
            .into_iter()
            .map(Rgbw::of_levels)
            .collect()
    }

    async fn pins_show(&self, what: &str, colours: &[Rgbw]) {
        let shown = timeout(PATIENCE, async {
            while self.lit_on_pins() != colours {
                self.bench.advance(0.25);
                sleep(Duration::from_millis(5)).await;
            }
        });

        assert!(
            shown.await.is_ok(),
            "the pins never showed {what}: {:?} {:#?}",
            self.lit_on_pins(),
            self.lines()
        );
    }

    fn lines(&self) -> Vec<String> {
        self.bench
            .simulator
            .scripts()
            .iter()
            .flat_map(|script| script.lines())
            .filter(|line| line.starts_with("SET_LED") && line.contains("SYNC=0"))
            .map(str::to_owned)
            .collect()
    }

    fn scripts(&self) -> usize {
        self.bench
            .simulator
            .scripts()
            .iter()
            .filter(|script| script.contains("SYNC=0"))
            .count()
    }

    async fn print(&mut self, gcode: &str) {
        self.bench
            .write_gcode("benchy.gcode", &format!("M109 S200\nG28\n{gcode}"));
        self.client
            .ask("printer.print.start", json!({"filename": "benchy.gcode"}))
            .await
            .unwrap();
        self.bench.advance(0.25);
        self.bench.sees_job(JobState::Printing).await;
    }

    fn extrudes(&self) {
        self.bench.advance_until(|status| {
            status
                .raw("print_stats")
                .is_some_and(|print| print["print_duration"].as_f64() > Some(0.0))
        });
    }

    async fn is_followed(&mut self) {
        self.extrudes();
        self.sees("the print", |status| status.now.stage == Stage::Printing)
            .await;
    }

    async fn passes(&self, seconds: u32) {
        for _ in 0..seconds {
            self.bench.advance(1.0);
            sleep(Duration::from_millis(2)).await;
        }
    }

    async fn ends(&self) {
        for _ in 0..600 {
            let is_over = self
                .bench
                .simulator
                .status()
                .raw("print_stats")
                .is_some_and(|print| print["state"] == "complete");

            if is_over {
                return;
            }

            self.passes(1).await;
        }

        panic!("the print never ended");
    }

    async fn calls_from_a_macro(&self, method: &str, params: Value) {
        let params = serde_json::from_value::<Map<_, _>>(params).unwrap();

        let called = timeout(PATIENCE, async {
            while self
                .bench
                .simulator
                .call_remote_method(method, &params)
                .is_err()
            {
                sleep(Duration::from_millis(5)).await;
            }
        });

        called.await.unwrap();
    }
}

fn effect_of(state: &Value) -> (Value, Value) {
    let first = &state["seg"][0];

    (first["fx"].clone(), first["col"][0].clone())
}

#[tokio::test]
async fn both_kinds_of_strip_follow_a_print_from_heating_to_done() {
    let mut lit = Lit::with_both_used(quick()).await;
    let looks = StageLooks::default();
    let shows_a_bar_of = |colour: Rgbw| {
        move |state: &Value| effect_of(state) == (json!(BAR), json!(colour.channels()))
    };

    lit.print(PRINT).await;

    let heating = lit
        .wled
        .shows("the heating", shows_a_bar_of(looks.heating.color))
        .await;

    lit.passes(3).await;
    lit.wled
        .shows("more warmth", |state| {
            state["seg"][0]["ix"].as_u64() > heating["seg"][0]["ix"].as_u64()
        })
        .await;

    lit.extrudes();
    lit.wled
        .shows("the print", shows_a_bar_of(looks.printing.color))
        .await;

    lit.ends().await;
    lit.wled
        .shows("the end", |state| {
            effect_of(state) == (json!(0), json!(looks.done.color.channels()))
        })
        .await;
    lit.pins_show("the end", &[looks.done.color; 3]).await;

    lit.passes(1).await;

    let status = lit
        .sees("the end", |status| {
            status
                .strips
                .iter()
                .all(|strip| strip.pixels.iter().all(|pixel| *pixel == looks.done.color))
        })
        .await;

    assert!(status.strips.iter().all(|strip| strip.trouble.is_none()));
    assert_eq!(lit.wled.most_at_once(), 1);
}

#[tokio::test]
async fn a_bar_on_klippers_pins_grows_with_the_print() {
    let mut lit = Lit::with_both_used(quick()).await;
    let looks = StageLooks::default();

    lit.print("G1 X100 E10 F300\nG1 X0 E20\nG1 X100 E30\nG1 X0 E40\nG1 X100 E50\nG1 X0 E60\n")
        .await;

    let grown = timeout(PATIENCE, async {
        while lit.lit_on_pins()[0] != looks.printing.color {
            lit.passes(1).await;
        }
    });

    assert!(grown.await.is_ok(), "{:?}", lit.lit_on_pins());

    let shown = lit.lit_on_pins();

    assert_ne!(shown[2], looks.printing.color);
}

#[tokio::test]
async fn however_many_layers_a_print_has_klipper_gets_only_so_many_lines_for_its_lights() {
    let most = 12;
    let mut lit = Lit::with_both_used(LightLimits {
        rest_in_a_print: Duration::from_millis(1),
        lines_in_a_print: most,
        lines_kept_for_stages: 4,
        klipper_shows_within: Duration::from_millis(1),
        ..quick()
    })
    .await;
    let layers = "G1 X120 E1 F3000\nG1 X100 E1\n".repeat(100);

    let before = lit.lines().len();

    lit.print(&layers).await;

    let during = loop {
        let lines = lit.lines().len() - before;
        let is_over = lit
            .bench
            .simulator
            .status()
            .raw("print_stats")
            .is_some_and(|print| print["state"] == "complete");

        if is_over {
            break lines;
        }

        lit.passes(1).await;
    };

    assert!(during >= most - 4, "{during}");
    assert!(during <= most, "{during}");

    lit.pins_show("the end", &[StageLooks::default().done.color; 3])
        .await;
}

#[tokio::test]
async fn during_a_print_the_lights_rest_between_two_scripts() {
    let mut lit = Lit::with_both_used(LightLimits {
        rest_in_a_print: LightLimits::default().rest_in_a_print,
        ..quick()
    })
    .await;

    lit.print("G1 X100 E10 F300\nG1 X0 E20\nG1 X100 E30\nG1 X0 E40\n")
        .await;
    lit.extrudes();
    sleep(LONG_ENOUGH_TO_SEE_NOTHING).await;

    let before = lit.scripts();

    lit.passes(60).await;

    assert!(lit.scripts() - before <= 1, "{:#?}", lit.lines());
}

#[tokio::test]
async fn while_klipper_is_busy_only_one_script_waits_and_then_the_newest_colour_comes() {
    let mut lit = Lit::with_both_used(quick()).await;

    lit.print(PRINT).await;
    lit.passes(2).await;
    sleep(LONG_ENOUGH_TO_SEE_NOTHING).await;

    let before = lit.scripts();

    for colour in [Rgbw::rgb(1, 0, 0), Rgbw::rgb(2, 0, 0), RED] {
        lit.ask(
            "tiller.lights.set",
            json!({"strip": ON_PINS, "look": still(colour)}),
        )
        .await;
        sleep(Duration::from_millis(50)).await;
    }

    assert!(lit.scripts() - before <= 1, "{:#?}", lit.lines());

    lit.pins_show("the newest colour", &[RED; 3]).await;

    assert!(
        !lit.lines().iter().any(|line| line.contains("RED=0.0078")),
        "{:#?}",
        lit.lines()
    );
}

#[tokio::test]
async fn nothing_lights_up_that_nobody_turned_on() {
    let mut lit = Lit::start(quick()).await;

    let before = lit.wled.state();

    lit.print("G1 X100 E10 F3000\n").await;
    lit.ends().await;
    sleep(LONG_ENOUGH_TO_SEE_NOTHING).await;

    let status = lit.status().await;

    assert_eq!(lit.lines(), Vec::<String>::new());
    assert_eq!(lit.wled.posted(), Vec::<Value>::new());
    assert_eq!(lit.wled.state(), before);
    assert!(
        status
            .strips
            .iter()
            .all(|strip| strip.follows == StripFollows::Nothing)
    );
}

#[tokio::test]
async fn a_print_that_was_over_before_somebody_turned_the_lights_on_shows_nothing() {
    let mut lit = Lit::start(quick()).await;

    lit.print("G1 X100 E10 F3000\n").await;
    lit.ends().await;
    lit.save(ON_WLED, follows_the_print()).await;
    lit.wled
        .shows("nothing", |state| state["on"] == false)
        .await;

    assert!(lit.wled.posted().iter().all(|posted| posted["on"] == false));
}

#[tokio::test]
async fn a_wled_gone_during_a_print_holds_up_nothing_and_is_painted_when_it_is_back() {
    let mut lit = Lit::with_both_used(quick()).await;

    lit.print("G1 X100 E10 F300\nG1 X0 E20\n").await;
    lit.wled.goes_away().await;

    let status = lit
        .sees("the trouble", |status| {
            status.strips.iter().any(|strip| strip.trouble.is_some())
        })
        .await;
    let wled = &status.strips[1];

    assert_eq!(wled.strip, ON_WLED);
    assert_eq!(
        wled.trouble.as_deref().unwrap().split(':').next(),
        Some("could not be reached")
    );
    assert!(!wled.is_there);

    lit.ends().await;
    lit.pins_show("the end", &[StageLooks::default().done.color; 3])
        .await;
    lit.wled.starts_again();
    lit.wled
        .shows("the end", |state| {
            effect_of(state).1 == json!(StageLooks::default().done.color.channels())
        })
        .await;
    lit.sees("no trouble", |status| {
        status.strips.iter().all(|strip| strip.trouble.is_none())
    })
    .await;
}

#[tokio::test]
async fn a_wled_that_is_silent_or_talks_nonsense_is_asked_less_and_less_and_one_at_a_time() {
    let mut lit = Lit::with_both_used(quick()).await;

    lit.wled.talks_nonsense(true);
    lit.sees("the nonsense", |status| {
        status.strips[1].trouble.as_deref() == Some("its answer is not that of a WLED")
    })
    .await;

    let asked = lit.wled.asked();

    sleep(LONG_ENOUGH_TO_SEE_NOTHING).await;

    assert!(lit.wled.asked() - asked <= 8);

    lit.wled.talks_nonsense(false);
    lit.sees("no trouble", |status| status.strips[1].trouble.is_none())
        .await;
    lit.wled.falls_silent();
    lit.sees("the silence", |status| {
        status.strips[1]
            .trouble
            .as_deref()
            .is_some_and(|trouble| trouble.contains("did not answer within"))
    })
    .await;

    assert_eq!(lit.wled.most_at_once(), 1);
}

#[tokio::test]
async fn a_press_during_a_print_holds_on_its_part_until_the_next_print() {
    let mut lit = Lit::start(quick()).await;
    let parts = json!({"is_used": true, "parts": [
        {"name": "logo", "first": 1, "last": 1},
        {"name": "chamber", "first": 2, "last": 3}
    ]});

    lit.save(ON_PINS, parts.clone()).await;
    lit.save(ON_WLED, parts).await;
    lit.print("G1 X100 E10 F300\nG1 X0 E20\n").await;
    lit.is_followed().await;

    for strip in [ON_PINS, ON_WLED] {
        let pressed = lit
            .ask(
                "tiller.lights.set",
                json!({"strip": strip, "part": "chamber", "look": still(RED)}),
            )
            .await;
        let strip = pressed
            .strips
            .iter()
            .find(|other| other.strip == strip)
            .unwrap();

        assert_eq!(strip.follows, StripFollows::Person);
        assert_eq!(strip.held[0].part.as_deref(), Some("chamber"));
    }

    lit.wled
        .shows("the press", |state| {
            state["seg"][1]["col"][0] == json!(RED.channels())
        })
        .await;
    lit.ends().await;

    let done = StageLooks::default().done.color;

    lit.pins_show("the end beside the press", &[done, RED, RED])
        .await;
    lit.print("G1 X100 E10 F300\nG1 X0 E20\n").await;
    lit.follows(ON_PINS, StripFollows::Print).await;
    lit.follows(ON_WLED, StripFollows::Print).await;
}

#[tokio::test]
async fn a_release_gives_the_strip_back_to_the_print() {
    let mut lit = Lit::with_both_used(quick()).await;

    lit.ask(
        "tiller.lights.set",
        json!({"strip": ON_PINS, "look": still(RED)}),
    )
    .await;
    lit.pins_show("the press", &[RED; 3]).await;
    lit.ask("tiller.lights.release", json!({"strip": ON_PINS}))
        .await;
    lit.pins_show("nothing", &[Rgbw::DARK; 3]).await;
}

#[tokio::test]
async fn what_a_macro_sets_stays_until_the_next_stage_and_is_not_fought_over() {
    let mut lit = Lit::with_both_used(quick()).await;
    let done = StageLooks::default().done.color;
    let blue = Rgbw::rgb(0, 0, 255);

    lit.print("G1 X100 E10 F300\nG1 X0 E20\n").await;
    lit.is_followed().await;
    sleep(LONG_ENOUGH_TO_SEE_NOTHING).await;
    lit.client
        .call(SCRIPT, json!({"script": "SET_LED LED=toolhead BLUE=1"}))
        .await;
    lit.pins_show("the colour of the macro", &[blue; 3]).await;
    lit.passes(1).await;
    lit.follows(ON_PINS, StripFollows::Outside).await;

    let before = lit.scripts();

    lit.passes(10).await;

    assert_eq!(lit.lit_on_pins(), [blue; 3]);
    assert_eq!(lit.scripts(), before);

    lit.ends().await;
    lit.pins_show("the end", &[done; 3]).await;
    lit.follows(ON_PINS, StripFollows::Print).await;
}

#[tokio::test]
async fn a_change_in_wleds_own_app_stays_until_the_next_stage() {
    let mut lit = Lit::with_both_used(quick()).await;

    lit.print("G1 X100 E10 F300\nG1 X0 E20\n").await;
    lit.extrudes();
    lit.wled
        .shows("the print", |state| {
            effect_of(state).1 == json!(StageLooks::default().printing.color.channels())
        })
        .await;
    sleep(LONG_ENOUGH_TO_SEE_NOTHING).await;
    lit.wled
        .is_changed_in_its_own_app(&json!({"seg": [{"id": 0, "fx": 9}]}));
    lit.follows(ON_WLED, StripFollows::Outside).await;

    let posted = lit.wled.posted().len();

    lit.passes(5).await;

    assert_eq!(lit.wled.posted().len(), posted);

    lit.ends().await;
    lit.follows(ON_WLED, StripFollows::Print).await;
    lit.wled
        .shows("the end", |state| effect_of(state).0 == json!(0))
        .await;
}

#[tokio::test]
async fn a_wled_that_started_again_is_painted_again() {
    let mut lit = Lit::with_both_used(quick()).await;

    lit.wled.goes_away().await;
    lit.wled.starts_again();
    lit.wled
        .shows("nothing", |state| state["on"] == false)
        .await;
    lit.follows(ON_WLED, StripFollows::Print).await;
}

#[tokio::test]
async fn a_preview_ends_by_itself_and_gives_back_what_was_there() {
    let mut lit = Lit::start(LightLimits {
        preview: Duration::from_millis(600),
        ..quick()
    })
    .await;

    let before = lit.wled.state();
    let done = StageLooks::default().done.color;

    lit.client.run("SET_LED LED=toolhead BLUE=1").await.unwrap();
    lit.bench.advance(0.25);
    lit.sees("the colour before", |status| {
        status.strips[0].pixels == [Rgbw::rgb(0, 0, 255); 3]
    })
    .await;

    for strip in [ON_PINS, ON_WLED] {
        lit.ask(
            "tiller.lights.preview",
            json!({"strip": strip, "settings": {}, "stage": "done"}),
        )
        .await;
    }

    lit.follows(ON_PINS, StripFollows::Preview).await;
    lit.pins_show("the preview", &[done; 3]).await;
    lit.wled
        .shows("the preview", |state| {
            effect_of(state).1 == json!(done.channels())
        })
        .await;
    lit.pins_show("what was before", &[Rgbw::rgb(0, 0, 255); 3])
        .await;

    let after = lit
        .wled
        .shows("what was before", |state| {
            effect_of(state) == effect_of(&before)
        })
        .await;

    assert_eq!(after["bri"], before["bri"]);

    lit.follows(ON_PINS, StripFollows::Nothing).await;

    assert!(!lit.strip(ON_PINS).await.settings.is_used);
}

#[tokio::test]
async fn a_preview_can_be_ended_and_what_is_unfit_is_refused_in_words() {
    let mut lit = Lit::start(quick()).await;
    let overlapping = json!({"parts": [
        {"name": "logo", "first": 1, "last": 2},
        {"name": "chamber", "first": 2, "last": 3}
    ]});

    let refused = lit
        .refuses(
            "tiller.lights.preview",
            json!({"strip": ON_PINS, "settings": overlapping, "stage": "done"}),
        )
        .await;

    assert_eq!(refused, "\"logo\" and \"chamber\" both have light 2");
    assert_eq!(
        lit.refuses(
            "tiller.lights.save_strip",
            json!({"strip": ON_PINS, "settings": overlapping}),
        )
        .await,
        refused
    );
    assert_eq!(
        lit.refuses(
            "tiller.lights.save_strip",
            json!({"strip": "neopixel gone", "settings": {}}),
        )
        .await,
        "there is no strip of lights neopixel gone"
    );
    assert_eq!(
        lit.refuses(
            "tiller.lights.set",
            json!({"strip": ON_PINS, "look": still(RED)}),
        )
        .await,
        "the lights of neopixel toolhead are not turned on in tiller"
    );

    lit.ask(
        "tiller.lights.preview",
        json!({"strip": ON_PINS, "settings": {}, "stage": "done"}),
    )
    .await;
    lit.pins_show("the preview", &[StageLooks::default().done.color; 3])
        .await;
    lit.ask("tiller.lights.end_preview", json!({"strip": ON_PINS}))
        .await;
    lit.pins_show("nothing", &[Rgbw::DARK; 3]).await;
}

#[tokio::test]
async fn scenes_are_kept_renamed_applied_and_deleted() {
    let mut lit = Lit::with_both_used(quick()).await;
    let scene = |name: &str| {
        json!({"name": name, "looks": [
            {"strip": ON_PINS, "look": still(RED)},
            {"strip": ON_WLED, "look": still(RED)}
        ]})
    };

    lit.ask(
        "tiller.lights.save_scene",
        json!({"scene": scene("evening")}),
    )
    .await;

    let renamed = lit
        .ask(
            "tiller.lights.save_scene",
            json!({"scene": scene("night"), "instead_of": "evening"}),
        )
        .await;

    assert_eq!(renamed.scenes.len(), 1);
    assert_eq!(renamed.scenes[0].name, "night");

    lit.ask("tiller.lights.apply_scene", json!({"name": "night"}))
        .await;
    lit.pins_show("the scene", &[RED; 3]).await;
    lit.wled
        .shows("the scene", |state| {
            effect_of(state).1 == json!(RED.channels())
        })
        .await;

    let deleted = lit
        .ask("tiller.lights.delete_scene", json!({"name": "night"}))
        .await;

    assert_eq!(deleted.scenes.len(), 0);
    assert_eq!(
        lit.refuses("tiller.lights.apply_scene", json!({"name": "night"}))
            .await,
        "there is no scene named \"night\""
    );
}

#[tokio::test]
async fn a_strip_that_grew_shorter_says_which_part_is_beyond_its_end() {
    let mut lit = Lit::start(quick()).await;

    lit.save(
        ON_WLED,
        json!({"is_used": true, "parts": [
            {"name": "chamber", "first": 1, "last": 2, "always": still(RED)},
            {"name": "logo", "first": 3, "last": 4, "always": still(RED)}
        ]}),
    )
    .await;
    lit.wled
        .shows("two parts", |state| {
            state["seg"].as_array().unwrap().len() == 2
        })
        .await;
    lit.wled.has_leds(2);

    let status = lit
        .sees("a part beyond the end", |status| {
            status.strips[1].parts_beyond_the_end == ["logo"]
        })
        .await;

    assert_eq!(status.strips[1].leds, Some(2));

    lit.wled
        .shows("one part", |state| {
            state["seg"].as_array().unwrap().len() == 1
        })
        .await;
}

#[tokio::test]
async fn settings_outlast_a_restart_and_a_strip_that_is_gone_can_be_forgotten() {
    let folder = tempfile::tempdir().unwrap();

    Store::open(&folder.path().join("data"), Bounds::default())
        .unwrap()
        .keep_lights(&json!({
            "strips": {
                ON_PINS: {"is_used": true, "brightness": 50},
                "neopixel gone": {"is_used": true}
            },
            "goes_out_after_minutes": 3
        }))
        .unwrap();

    let mut lit = Lit::start_in(folder, quick()).await;

    let status = lit.status().await;

    assert_eq!(status.goes_out_after_minutes, 3);
    assert_eq!(lit.strip(ON_PINS).await.settings.brightness, 50);
    assert!(!lit.strip("neopixel gone").await.is_there);

    lit.ask(
        "tiller.lights.forget_strip",
        json!({"strip": "neopixel gone"}),
    )
    .await;
    lit.ask(
        "tiller.lights.save_looks",
        json!({"looks": {"done": still(RED)}, "goes_out_after_minutes": 0}),
    )
    .await;

    let kept = lit
        .bench
        .app
        .store()
        .read(|store| Ok(store.lights()?))
        .await;
    let kept = kept.unwrap().unwrap();

    assert_eq!(kept["strips"].as_object().unwrap().len(), 1);
    assert_eq!(kept["strips"][ON_PINS]["brightness"], 50);
    assert_eq!(kept["looks"]["done"]["color"], "#ff0000");
    assert_eq!(kept["goes_out_after_minutes"], 0);
}

#[tokio::test]
async fn everybody_hears_of_a_change() {
    let mut lit = Lit::start(quick()).await;

    let mut other = lit.bench.connect().await;

    lit.save(ON_PINS, follows_the_print()).await;

    let heard = timeout(PATIENCE, async {
        loop {
            let params = other.hears(CHANGED).await;
            let now = serde_json::from_value::<LightsStatus>(params[0].clone()).unwrap();

            if now.strips[0].settings.is_used {
                return;
            }
        }
    });

    heard.await.unwrap();
}

#[tokio::test]
async fn a_wled_answers_moonrakers_calls_in_moonrakers_shapes() {
    let mut lit = Lit::start(quick()).await;

    let (code, listed) = lit.bench.get("/machine/wled/strips").await;

    assert_eq!(code, 200);
    assert_eq!(
        listed["result"],
        json!({"strips": {"case": {
            "strip": "case",
            "status": "on",
            "chain_count": 4,
            "preset": -1,
            "brightness": 128,
            "intensity": -1,
            "speed": -1,
            "error": null
        }}})
    );
    assert!(serde_json::from_value::<WledStrips>(listed["result"].clone()).is_ok());

    let off = lit
        .client
        .ask("machine.wled.off", json!({"case": null, "gone": null}))
        .await
        .unwrap();

    assert_eq!(off["case"]["status"], "off");
    assert_eq!(off["gone"], json!({"error": "strip_not_found"}));
    assert_eq!(lit.wled.state()["on"], false);

    let toggled = lit
        .client
        .ask("machine.wled.toggle", json!({"case": null}))
        .await
        .unwrap();

    assert_eq!(toggled["case"]["status"], "on");
    assert_eq!(effect_of(&lit.wled.state()).1, json!([128, 128, 128, 128]));

    let (code, preset) = lit
        .bench
        .post(
            "/machine/wled/strip?strip=case&action=on&preset=3&brightness=200&speed=50",
            &json!({}),
        )
        .await;

    assert_eq!(code, 200);
    assert_eq!(preset["result"]["case"]["preset"], 3);
    assert_eq!(preset["result"]["case"]["brightness"], 200);
    assert_eq!(preset["result"]["case"]["speed"], 50);

    let (code, one) = lit.bench.get("/machine/wled/strip?strip=case").await;

    assert_eq!(code, 200);
    assert_eq!(one["result"], preset["result"]);
}

#[tokio::test]
async fn what_moonraker_refuses_of_a_wled_is_refused_in_its_words() {
    let mut lit = Lit::start(quick()).await;

    assert_eq!(
        lit.client.ask("machine.wled.on", json!({})).await,
        Err((400, "No arguments provided".to_owned()))
    );
    assert_eq!(
        lit.client
            .ask("machine.wled.get_strip", json!({"strip": "gone"}))
            .await,
        Err((400, "No valid strip named gone".to_owned()))
    );
    assert_eq!(
        lit.client
            .ask(
                "machine.wled.post_strip",
                json!({"strip": "case", "action": "Dance"})
            )
            .await,
        Err((400, "Invalid requested action 'dance'".to_owned()))
    );

    lit.wled.goes_away().await;

    let away = lit
        .refuses(
            "machine.wled.post_strip",
            json!({"strip": "case", "action": "on"}),
        )
        .await;

    assert!(
        away.starts_with("WLED: Error could not be reached"),
        "{away}"
    );

    let components = lit.client.ask("server.info", json!({})).await.unwrap()["components"].clone();

    assert!(components.as_array().unwrap().contains(&json!("wled")));
}

#[tokio::test]
async fn a_wled_that_fails_in_a_batch_says_so_beside_the_others() {
    let working = PretendWled::start(4);
    let mut gone = PretendWled::start(4);

    gone.goes_away().await;

    let sections = [("case", section_of(&working)), ("shelf", section_of(&gone))];
    let bench = bench_with_wleds(tempfile::tempdir().unwrap(), quick(), sections).await;
    let mut client = bench.connect().await;

    let asked = json!({"case": null, "shelf": null});
    let answered = client.ask("machine.wled.on", asked).await.unwrap();

    assert_eq!(answered["case"]["status"], "on");

    let error = answered["shelf"]["error"].as_str().unwrap();

    assert!(
        error.starts_with("WLED: Error could not be reached"),
        "{error}"
    );
    assert_eq!(answered["shelf"].as_object().unwrap().len(), 1);
}

#[tokio::test]
async fn a_printer_without_a_wled_has_no_calls_for_one() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;

    let refused = client.ask("machine.wled.strips", json!({})).await;

    assert_eq!(refused.unwrap_err().0, -32601);
}

#[tokio::test]
async fn a_person_switching_the_wled_wins_over_the_print() {
    let mut lit = Lit::with_both_used(quick()).await;

    lit.print("G1 X100 E10 F300\nG1 X0 E20\n").await;
    lit.is_followed().await;
    lit.client
        .ask("machine.wled.off", json!({"case": null}))
        .await
        .unwrap();
    lit.follows(ON_WLED, StripFollows::Person).await;
    lit.ends().await;
    sleep(LONG_ENOUGH_TO_SEE_NOTHING).await;

    assert_eq!(lit.wled.state()["on"], false);

    lit.ask("tiller.lights.release", json!({"strip": ON_WLED}))
        .await;
    lit.wled.shows("the end", |state| state["on"] == true).await;
}

#[tokio::test]
async fn macros_for_moonrakers_wled_work_as_they_are() {
    let mut lit = Lit::start(quick()).await;

    lit.calls_from_a_macro("set_wled_state", json!({"strip": "case", "state": "OFF"}))
        .await;
    lit.wled
        .shows("nothing", |state| state["on"] == false)
        .await;

    lit.calls_from_a_macro(
        "set_wled",
        json!({"strip": "case", "red": 1.0, "green": 0.0, "blue": 0.0, "white": 0.0,
               "index": -1, "transmit": 0}),
    )
    .await;
    lit.calls_from_a_macro(
        "set_wled",
        json!({"strip": "case", "red": 0.0, "green": 0.0, "blue": 1.0, "white": 0.0,
               "index": 2, "transmit": 1}),
    )
    .await;
    lit.wled
        .shows("lights one by one", |state| state["seg"][0]["frz"] == true)
        .await;

    let last = lit.wled.posted().pop().unwrap();

    assert_eq!(
        last["seg"]["i"],
        json!([0, 1, "FF000000", 1, 2, "0000FF00", 2, 4, "FF000000"])
    );

    lit.follows(ON_WLED, StripFollows::Nothing).await;
}

#[tokio::test]
async fn nothing_waits_for_a_klipper_that_is_gone_and_only_the_newest_colour_comes_after_it() {
    let mut lit = Lit::with_both_used(quick()).await;

    lit.bench.simulator.vanish().unwrap();
    lit.bench.reaches(KlippyState::Disconnected).await;

    let before = lit.scripts();

    for colour in [Rgbw::rgb(1, 0, 0), Rgbw::rgb(2, 0, 0), RED] {
        lit.ask(
            "tiller.lights.set",
            json!({"strip": ON_PINS, "look": still(colour)}),
        )
        .await;
    }

    assert!(!lit.strip(ON_PINS).await.is_there);

    lit.bench.simulator.come_back(Arrival::Ready).unwrap();
    lit.bench.reaches(KlippyState::Ready).await;
    lit.pins_show("the newest colour", &[RED; 3]).await;

    assert_eq!(lit.scripts(), before + 1, "{:#?}", lit.lines());
}

#[tokio::test]
async fn a_shut_down_klipper_gets_no_colours_while_the_wled_shows_the_failure() {
    let mut lit = Lit::with_both_used(quick()).await;

    lit.print("G1 X100 E10 F300\nG1 X0 E20\n").await;
    lit.is_followed().await;
    lit.bench.simulator.shut_down("MCU shutdown").unwrap();
    lit.bench.reaches(KlippyState::Shutdown).await;

    let before = lit.scripts();

    lit.wled
        .shows("the failure", |state| {
            effect_of(state)
                == (
                    json!(1),
                    json!(StageLooks::default().failed.color.channels()),
                )
        })
        .await;
    sleep(LONG_ENOUGH_TO_SEE_NOTHING).await;

    assert_eq!(lit.scripts(), before);
}

#[tokio::test]
async fn a_restored_backup_lights_the_strips_as_they_were_set_up_then() {
    let mut lit = Lit::with_both_used(quick()).await;

    lit.client
        .ask("server.database.post_backup", json!({"filename": "one.db"}))
        .await
        .unwrap();
    lit.save(ON_PINS, json!({"is_used": false})).await;
    lit.bench
        .post("/server/database/restore", &json!({"filename": "one.db"}))
        .await;
    lit.client = lit.bench.connect().await;

    assert!(lit.strip(ON_PINS).await.settings.is_used);
}

#[tokio::test]
async fn a_preview_begun_again_at_once_on_klippers_pins_stands() {
    let limits = quick();
    let mut lit = Lit::start(limits.clone()).await;
    let done = StageLooks::default().done.color;

    lit.ask(
        "tiller.lights.preview",
        json!({"strip": ON_PINS, "settings": {}, "stage": "done"}),
    )
    .await;
    lit.pins_show("the first preview", &[done; 3]).await;
    lit.sees("the first preview in status", |status| {
        status.strips[0].pixels == [done; 3]
    })
    .await;

    lit.ask("tiller.lights.end_preview", json!({"strip": ON_PINS}))
        .await;

    let restored = timeout(PATIENCE, async {
        while lit.lit_on_pins() != [Rgbw::DARK; 3] {
            sleep(Duration::from_millis(5)).await;
        }
    });

    assert!(restored.await.is_ok(), "{:?}", lit.lit_on_pins());

    sleep(Duration::from_millis(10)).await;

    lit.ask(
        "tiller.lights.preview",
        json!({"strip": ON_PINS, "settings": {}, "stage": "done"}),
    )
    .await;

    lit.pins_show("the second preview", &[done; 3]).await;
    sleep(limits.klipper_shows_within * 3).await;
    lit.bench.advance(0.25);
    sleep(limits.klipper_shows_within).await;

    assert_eq!(lit.strip(ON_PINS).await.follows, StripFollows::Preview);
    assert_eq!(lit.lit_on_pins(), [done; 3]);
}

#[tokio::test]
async fn a_second_preview_with_another_picture_gives_back_what_was_there_before_the_first() {
    let limits = quick();
    let mut lit = Lit::start(limits.clone()).await;
    let blue = Rgbw::rgb(0, 0, 255);
    let done = StageLooks::default().done.color;
    let failed = StageLooks::default().failed.color;

    lit.client.run("SET_LED LED=toolhead BLUE=1").await.unwrap();
    lit.bench.advance(0.25);
    lit.sees("the colour before", |status| {
        status.strips[0].pixels == [blue; 3]
    })
    .await;

    lit.ask(
        "tiller.lights.preview",
        json!({"strip": ON_PINS, "settings": {}, "stage": "done"}),
    )
    .await;
    lit.pins_show("the first preview", &[done; 3]).await;
    lit.sees("the first preview in status", |status| {
        status.strips[0].pixels == [done; 3]
    })
    .await;

    lit.ask("tiller.lights.end_preview", json!({"strip": ON_PINS}))
        .await;

    let restored = timeout(PATIENCE, async {
        while lit.lit_on_pins() != [blue; 3] {
            sleep(Duration::from_millis(5)).await;
        }
    });

    assert!(restored.await.is_ok(), "{:?}", lit.lit_on_pins());

    sleep(Duration::from_millis(10)).await;

    lit.ask(
        "tiller.lights.preview",
        json!({"strip": ON_PINS, "settings": {}, "stage": "failed"}),
    )
    .await;

    lit.pins_show("the second preview", &[failed; 3]).await;
    sleep(limits.klipper_shows_within * 3).await;
    lit.bench.advance(0.25);
    sleep(limits.klipper_shows_within).await;

    assert_eq!(lit.strip(ON_PINS).await.follows, StripFollows::Preview);
    assert_eq!(lit.lit_on_pins(), [failed; 3]);

    lit.ask("tiller.lights.end_preview", json!({"strip": ON_PINS}))
        .await;
    lit.pins_show("what was before the first preview", &[blue; 3])
        .await;
    lit.follows(ON_PINS, StripFollows::Nothing).await;
}

#[tokio::test]
async fn a_preview_begun_again_at_once_on_a_wled_stands_and_gives_back_what_was_before() {
    let limits = quick();
    let mut lit = Lit::start(limits.clone()).await;

    let before = lit.wled.state();
    let done = StageLooks::default().done.color;
    let failed = StageLooks::default().failed.color;

    lit.ask(
        "tiller.lights.preview",
        json!({"strip": ON_WLED, "settings": {}, "stage": "done"}),
    )
    .await;
    lit.wled
        .shows("the first preview", |state| {
            effect_of(state).1 == json!(done.channels())
        })
        .await;

    lit.ask("tiller.lights.end_preview", json!({"strip": ON_WLED}))
        .await;
    lit.wled
        .shows("what was before", |state| {
            effect_of(state) == effect_of(&before)
        })
        .await;

    lit.ask(
        "tiller.lights.preview",
        json!({"strip": ON_WLED, "settings": {}, "stage": "done"}),
    )
    .await;
    lit.wled
        .shows("the same preview again", |state| {
            effect_of(state).1 == json!(done.channels())
        })
        .await;

    sleep(limits.look_at_a_wled_every * 3).await;

    assert_eq!(lit.strip(ON_WLED).await.follows, StripFollows::Preview);
    assert_eq!(effect_of(&lit.wled.state()).1, json!(done.channels()));

    lit.ask("tiller.lights.end_preview", json!({"strip": ON_WLED}))
        .await;
    lit.wled
        .shows("what was before", |state| {
            effect_of(state) == effect_of(&before)
        })
        .await;

    lit.ask(
        "tiller.lights.preview",
        json!({"strip": ON_WLED, "settings": {}, "stage": "failed"}),
    )
    .await;
    lit.wled
        .shows("another preview", |state| {
            effect_of(state).1 == json!(failed.channels())
        })
        .await;

    sleep(limits.look_at_a_wled_every * 3).await;

    assert_eq!(lit.strip(ON_WLED).await.follows, StripFollows::Preview);
    assert_eq!(effect_of(&lit.wled.state()).1, json!(failed.channels()));

    lit.ask("tiller.lights.end_preview", json!({"strip": ON_WLED}))
        .await;

    let after = lit
        .wled
        .shows("what was before the first preview", |state| {
            effect_of(state) == effect_of(&before)
        })
        .await;

    assert_eq!(after["bri"], before["bri"]);

    lit.follows(ON_WLED, StripFollows::Nothing).await;
}

#[tokio::test]
async fn a_change_taken_back_within_told_every_is_still_told_after_an_answer() {
    let mut lit = Lit::start(LightLimits {
        told_every: Duration::from_millis(400),
        ..quick()
    })
    .await;

    let mut other = lit.bench.connect().await;

    lit.save(ON_PINS, follows_the_print()).await;

    timeout(PATIENCE, async {
        loop {
            let params = other.hears(CHANGED).await;
            let now = serde_json::from_value::<LightsStatus>(params[0].clone()).unwrap();

            if now.strips[0].settings.is_used && now.strips[0].follows == StripFollows::Print {
                return;
            }
        }
    })
    .await
    .unwrap();

    let pressed = serde_json::from_value::<LightsStatus>(
        other
            .ask(
                "tiller.lights.set",
                json!({"strip": ON_PINS, "look": still(RED)}),
            )
            .await
            .unwrap(),
    )
    .unwrap();

    assert_eq!(pressed.strips[0].follows, StripFollows::Person);

    lit.ask("tiller.lights.release", json!({"strip": ON_PINS}))
        .await;

    let heard = timeout(Duration::from_secs(2), async {
        loop {
            let params = other.hears(CHANGED).await;
            let now = serde_json::from_value::<LightsStatus>(params[0].clone()).unwrap();

            if now.strips[0].follows == StripFollows::Print {
                return;
            }
        }
    });

    assert!(
        heard.await.is_ok(),
        "the app that got the in-between answer was never told the last state"
    );
}

#[tokio::test]
async fn nothing_is_told_twice_when_nothing_changed() {
    let mut lit = Lit::start(quick()).await;

    let mut other = lit.bench.connect().await;

    lit.save(ON_PINS, follows_the_print()).await;

    timeout(PATIENCE, async {
        loop {
            let params = other.hears(CHANGED).await;
            let now = serde_json::from_value::<LightsStatus>(params[0].clone()).unwrap();

            if now.strips[0].settings.is_used && now.strips[0].follows == StripFollows::Print {
                return;
            }
        }
    })
    .await
    .unwrap();

    lit.status().await;
    lit.status().await;

    let extra = timeout(LONG_ENOUGH_TO_SEE_NOTHING, other.hears(CHANGED)).await;

    assert!(extra.is_err(), "got an unasked notification: {extra:?}");
}
