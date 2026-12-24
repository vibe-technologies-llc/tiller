use gpui::{Modifiers, MouseButton, TestAppContext, point, px, size};
use serde_json::json;
use tiller_client::{Viewer, ViewerCamera, ViewerFace};

use super::{Bench, server::Server, signing_in::Way};

const GCODE: &str = "\
M83
;LAYER_CHANGE
G1 X10 Y10 Z0.2 F6000
;TYPE:Outer wall
G1 X110 Y10 E5 F1200
G1 X110 Y110 E5
;LAYER_CHANGE
G1 X30 Y60 Z0.4 F6000
;TYPE:Sparse infill
G1 X90 Y60 E5 F4800
";
const VIEW: &str = "View toolpaths";
const FIRST_LAYER: &str = "Layer 1 of 2, 0.20 mm up";
const SECOND_LAYER: &str = "Layer 2 of 2, 0.40 mm up";
const TALL_ENOUGH_FOR_THE_WHOLE_PAGE: f32 = 1400.0;
const TOKEN: &str = "access.oneshot_token";

impl Bench {
    fn that_views(cx: &mut TestAppContext, server: &Server) -> Self {
        let mut bench = Self::live(cx, server);

        bench.has_room_for_the_whole_page();
        bench.view_from_the_menu();
        bench.until("the file is open", |bench| bench.shows("toolpaths"));
        bench
    }

    fn that_views_the_print(cx: &mut TestAppContext, server: &Server) -> Self {
        let mut bench = Self::live(cx, server);

        bench.has_room_for_the_whole_page();
        server.report(&at(after("G1 X110 Y10 E5 F1200")));
        bench.click(VIEW);
        bench.until("it is painted", |bench| {
            bench.shows("toolpaths") && bench.is_painted()
        });
        bench
    }

    fn has_room_for_the_whole_page(&mut self) {
        self.window
            .simulate_resize(size(px(1280.0), px(TALL_ENOUGH_FOR_THE_WHOLE_PAGE)));
    }

    fn view_from_the_menu(&mut self) {
        self.click("files");
        self.until("the folder is read", |bench| {
            bench.shows("deeds of benchy.gcode")
        });
        self.click("deeds of benchy.gcode");
        self.click(VIEW);
    }

    fn viewed<T>(&self, look: impl FnOnce(&Viewer) -> T) -> T {
        self.settle();
        self.window.read(|cx| {
            let page = self.shell.read(cx).page.clone().unwrap();
            let viewing = page.read(cx).viewer().unwrap().read(cx).viewing();

            look(viewing.read(cx).viewer())
        })
    }

    fn camera(&self) -> ViewerCamera {
        self.viewed(Viewer::camera)
    }

    fn viewer_draws(&self) -> [usize; 2] {
        self.settle();
        self.window.read(|cx| {
            let page = self.shell.read(cx).page.clone().unwrap();

            page.read(cx).viewer().unwrap().read(cx).times_drawn(cx)
        })
    }

    fn is_painted(&self) -> bool {
        self.settle();
        self.window.read(|cx| {
            let page = self.shell.read(cx).page.clone().unwrap();

            page.read(cx).viewer().unwrap().read(cx).is_painted(cx)
        })
    }
}

fn server(job: &str) -> Server {
    let server = Server::start("ready", job);

    server.keep("gcodes/benchy.gcode", GCODE);
    server
}

fn after(words: &str) -> usize {
    GCODE.find(words).unwrap() + words.len() + 1
}

fn at(position: usize) -> serde_json::Value {
    json!({"virtual_sdcard": {"file_position": position, "is_active": true}})
}

#[gpui::test]
fn a_file_is_opened_from_its_menu_and_seen_layer_by_layer(cx: &mut TestAppContext) {
    let server = server("standby");
    let mut bench = Bench::that_views(cx, &server);

    bench.until("it is painted", |bench| bench.is_painted());

    assert!(bench.shows(SECOND_LAYER));
    assert!(bench.shows("Outer wall"));
    assert!(!bench.shows(Viewer::FOLLOW));

    bench.click(Viewer::LAYER_DOWN);

    assert!(bench.shows(FIRST_LAYER));

    bench.click(Viewer::LAYER);
    bench.press("end");

    assert!(bench.shows(SECOND_LAYER));

    bench.press("home");

    assert!(bench.shows(FIRST_LAYER));
}

#[gpui::test]
fn the_layer_changes_while_the_slider_is_dragged(cx: &mut TestAppContext) {
    let server = server("standby");
    let mut bench = Bench::that_views(cx, &server);

    let track = bench.window.debug_bounds(Viewer::LAYER).unwrap();
    let grabbed = track.center() + point(track.size.width / 2.0 - px(4.0), px(0.0));
    let left_end = track.center() - point(track.size.width / 2.0, px(0.0));

    bench
        .window
        .simulate_mouse_down(grabbed, MouseButton::Left, Modifiers::default());
    bench
        .window
        .simulate_mouse_move(left_end, MouseButton::Left, Modifiers::default());

    assert!(bench.shows(FIRST_LAYER));

    bench
        .window
        .simulate_mouse_up(left_end, MouseButton::Left, Modifiers::default());

    assert!(bench.shows(FIRST_LAYER));
    assert_eq!(bench.viewed(Viewer::layer), 0);
}

#[gpui::test]
fn the_picture_turns_in_space_under_the_pointer_and_the_keys(cx: &mut TestAppContext) {
    let server = server("standby");
    let mut bench = Bench::that_views(cx, &server);

    bench.click("Seen In space");

    let first = bench.camera();
    let from = bench.window.debug_bounds("toolpaths").unwrap().center();
    let to = from + point(px(60.0), px(0.0));

    assert_eq!(first, ViewerCamera::on(ViewerFace::InSpace));

    bench
        .window
        .simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
    bench
        .window
        .simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
    bench
        .window
        .simulate_mouse_up(to, MouseButton::Left, Modifiers::default());

    let turned = bench.camera();

    assert_ne!(turned.turn(), first.turn());

    bench
        .window
        .simulate_mouse_move(from, None, Modifiers::default());

    assert_eq!(bench.camera(), turned);

    bench.press("home");

    assert_eq!(bench.camera(), first);

    bench.press("left");

    assert_ne!(bench.camera(), first);

    bench.click(ViewerCamera::WHOLE);
    bench.press("+");

    assert_eq!(bench.camera(), first);
}

#[gpui::test]
fn the_print_is_followed_until_a_person_looks_at_another_layer(cx: &mut TestAppContext) {
    let server = server("printing");
    let mut bench = Bench::that_views_the_print(cx, &server);

    assert!(bench.shows(FIRST_LAYER));
    assert!(bench.shows(Viewer::FOLLOW));

    server.report(&at(after("G1 X30 Y60 Z0.4 F6000")));
    bench.until("the next layer is shown", |bench| bench.shows(SECOND_LAYER));

    bench.click(Viewer::LAYER_DOWN);
    server.report(&at(after("G1 X90 Y60 E5 F4800") - 2));
    bench.warm_the_nozzle(&server, 44.0);

    assert!(bench.shows(FIRST_LAYER));
    assert!(bench.shows("Printed"));

    bench.click(Viewer::FOLLOW);

    assert!(bench.shows(SECOND_LAYER));
}

#[gpui::test]
fn a_reading_that_changes_nothing_shown_draws_nothing_again(cx: &mut TestAppContext) {
    let server = server("printing");
    let mut bench = Bench::that_views_the_print(cx, &server);

    bench.warm_the_nozzle(&server, 30.0);

    let before = bench.viewer_draws();

    bench.warm_the_nozzle(&server, 31.0);
    server.report(&at(after("G1 X110 Y10 E5 F1200") + 3));
    bench.warm_the_nozzle(&server, 32.0);

    assert_eq!(bench.viewer_draws(), before);

    server.report(&at(after("G1 X110 Y110 E5")));
    bench.until("what is printed is drawn", |bench| {
        bench.viewer_draws() != before
    });
}

#[gpui::test]
fn a_printer_that_asks_for_logins_is_asked_for_a_token(cx: &mut TestAppContext) {
    let server = Server::that_forces_logins();

    server.keep("gcodes/benchy.gcode", GCODE);

    let mut bench = Bench::signed_in(cx, &server, Way::User);
    let before = server.heard(TOKEN);

    bench.view_from_the_menu();
    bench.until("the file is open", |bench| bench.shows("toolpaths"));

    assert!(server.heard(TOKEN) > before);
}

#[gpui::test]
fn a_file_without_a_move_says_that_there_is_nothing_to_draw(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");

    server.keep("gcodes/benchy.gcode", "M104 S200\n");

    let mut bench = Bench::live(cx, &server);

    bench.view_from_the_menu();
    bench.until("it is told", |bench| {
        bench.viewed(|viewer| viewer.file().is_some())
    });

    assert!(!bench.shows("toolpaths"));
}
