use gpui::{Entity, TestAppContext, px, size};
use serde_json::json;

use super::{Bench, server::Server};
use crate::ui::pages::Lights;

const STATUS: &str = "tiller.lights.status";
const SAVE: &str = "tiller.lights.save_strip";
const SET: &str = "tiller.lights.set";
const PREVIEW: &str = "tiller.lights.preview";
const END: &str = "tiller.lights.end_preview";
const RELEASE: &str = "tiller.lights.release";
const APPLY: &str = "tiller.lights.apply_scene";
const FORGET_SCENE: &str = "tiller.lights.delete_scene";

const SWITCH: &str = "Follow prints";
const SET_UP: &str = "Set up case";
const TALL_ENOUGH_FOR_THE_WHOLE_PAGE: f32 = 2400.0;

impl Bench {
    fn with_the_lights(cx: &mut TestAppContext, server: &Server) -> Self {
        let mut bench = Self::live(cx, server);

        bench
            .window
            .simulate_resize(size(px(1280.0), px(TALL_ENOUGH_FOR_THE_WHOLE_PAGE)));
        bench.until("the page is offered", |bench| bench.shows("lights"));
        bench.click("lights");
        bench.until("the page is read", |bench| bench.shows(SWITCH));
        bench
    }

    fn lights(&self) -> Entity<Lights> {
        self.window.read(|cx| {
            let page = self.shell.read(cx).page.clone().unwrap();

            page.read(cx).lights().unwrap().clone()
        })
    }

    fn draws_of_the_strip(&self) -> usize {
        let lights = self.lights();

        self.settle();
        self.window.read(|cx| lights.read(cx).times_drawn(cx))
    }
}

#[gpui::test]
fn a_printer_without_strips_has_no_link_to_the_page(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let mut bench = Bench::live(cx, &server);

    bench.until_nothing_is_asked_any_more(&server);

    assert!(!bench.shows("lights"));
    assert_eq!(server.heard(STATUS), 0);
}

#[gpui::test]
fn one_switch_leaves_a_strip_alone_and_sets_no_colour(cx: &mut TestAppContext) {
    let server = Server::with_lights("standby");
    let mut bench = Bench::with_the_lights(cx, &server);

    bench.click(SWITCH);
    bench.until("it is sent", |_| server.heard(SAVE) == 1);

    assert_eq!(server.heard(SET), 0);
}

#[gpui::test]
fn a_colour_and_a_scene_are_shown_until_the_strip_follows_the_print_again(cx: &mut TestAppContext) {
    let server = Server::with_lights("printing");
    let mut bench = Bench::with_the_lights(cx, &server);

    bench.click("Show a colour");
    bench.click("Dark");
    bench.until("the colour is sent", |_| server.heard(SET) == 1);
    bench.until("a way back is offered", |bench| {
        bench.shows("Follow the print again")
    });
    bench.click("Follow the print again");
    bench.until("it follows", |_| server.heard(RELEASE) == 1);

    bench.click("Show Warm");
    bench.until("the scene is sent", |_| server.heard(APPLY) == 1);
}

#[gpui::test]
fn a_scene_is_deleted_only_after_a_yes(cx: &mut TestAppContext) {
    let server = Server::with_lights("standby");
    let mut bench = Bench::with_the_lights(cx, &server);

    bench.click("Delete Warm");

    assert!(bench.question().unwrap().contains("Warm"));
    assert_eq!(server.heard(FORGET_SCENE), 0);
}

#[gpui::test]
fn an_edit_stays_a_draft_and_leaving_the_page_ends_the_preview(cx: &mut TestAppContext) {
    let server = Server::with_lights("standby");
    let mut bench = Bench::with_the_lights(cx, &server);

    bench.click(SET_UP);
    bench.until("the draft is open", |bench| bench.shows("← All lights"));
    bench.click("Add a part");
    bench.until("it is a draft", |bench| bench.shows("Discard"));

    assert_eq!(server.heard(SAVE), 0);

    bench.click("Preview on the lights");
    bench.until("it is previewed", |_| server.follows() == json!("preview"));
    bench.click("dashboard");
    bench.until("the preview is ended", |_| server.heard(END) == 1);

    assert_eq!(server.heard(PREVIEW), 1);
}

#[gpui::test]
fn a_strip_leaves_room_for_its_picture(cx: &mut TestAppContext) {
    let server = Server::with_lights("standby");
    let mut bench = Bench::with_the_lights(cx, &server);

    bench.until_nothing_is_asked_any_more(&server);

    let strip = bench.window.debug_bounds("card case").unwrap();
    let scenes = bench.window.debug_bounds("card Scenes").unwrap();

    assert!(strip.bottom() < scenes.top());
}

#[gpui::test]
fn a_strip_is_drawn_again_only_when_its_lights_change(cx: &mut TestAppContext) {
    let server = Server::with_lights("standby");
    let mut bench = Bench::with_the_lights(cx, &server);

    bench.until_nothing_is_asked_any_more(&server);

    let before = bench.draws_of_the_strip();

    bench.warm_the_nozzle(&server, 215.0);

    assert_eq!(bench.draws_of_the_strip(), before);

    server.change_the_lights(|lights| lights["strips"][0]["pixels"] = json!(["#ff0000"]));
    bench.until("the strip is drawn again", |bench| {
        bench.draws_of_the_strip() > before
    });
}

#[gpui::test]
fn the_dashboard_switches_a_strip_and_shows_a_scene(cx: &mut TestAppContext) {
    let server = Server::with_lights("standby");
    let mut bench = Bench::live(cx, &server);

    bench
        .window
        .simulate_resize(size(px(1280.0), px(TALL_ENOUGH_FOR_THE_WHOLE_PAGE)));
    bench.until("the strip is there", |bench| bench.shows("case"));
    bench.click("case");
    bench.until("it is sent", |_| server.heard(SAVE) == 1);
    bench.click("Warm");
    bench.until("the scene is sent", |_| server.heard(APPLY) == 1);
    bench.click("All lights");
    bench.until("the page is open", |bench| bench.shows(SWITCH));
}
