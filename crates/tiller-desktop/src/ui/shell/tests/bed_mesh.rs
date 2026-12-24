use gpui::{Modifiers, MouseButton, TestAppContext, point, px, size};
use serde_json::{Value, json};
use tiller_client::{HeightScale, SurfaceView};
use tiller_theme::HEIGHTS;

use super::{Bench, server::Server};

const LOW_CORNER: [[f64; 3]; 3] = [[-0.3, 0.0, 0.0], [0.0, 0.0, 0.01], [0.0, 0.01, 0.02]];
const TALL_ENOUGH_FOR_THE_WHOLE_PAGE: f32 = 1600.0;
const MEASURE: &str = "BED_MESH_CALIBRATE";
const PROFILE: &str = "BED_MESH_PROFILE";

impl Bench {
    fn with_the_bed_mesh(cx: &mut TestAppContext, server: &Server) -> Self {
        let mut bench = Self::live(cx, server);

        bench
            .window
            .simulate_resize(size(px(1280.0), px(TALL_ENOUGH_FOR_THE_WHOLE_PAGE)));
        bench.click("bed-mesh");
        bench
    }

    fn bed_draws(&self) -> usize {
        self.settle();
        self.window.read(|cx| {
            let page = self.shell.read(cx).page.clone().unwrap();

            page.read(cx).bed_mesh().unwrap().read(cx).times_drawn(cx)
        })
    }

    fn looked_at(&self) -> SurfaceView {
        self.settle();
        self.window.read(|cx| {
            let page = self.shell.read(cx).page.clone().unwrap();
            let bed_mesh = page.read(cx).bed_mesh().unwrap().read(cx);

            bed_mesh.looked_at(cx)
        })
    }
}

fn mesh(name: &str) -> Value {
    json!({
        "profile_name": name,
        "mesh_min": [10.0, 10.0],
        "mesh_max": [210.0, 210.0],
        "probed_matrix": LOW_CORNER,
        "mesh_matrix": LOW_CORNER,
        "profiles": {"default": {"points": LOW_CORNER}, "warm": {"points": LOW_CORNER}}
    })
}

fn no_mesh() -> Value {
    json!({
        "profile_name": "",
        "mesh_min": [0.0, 0.0],
        "mesh_max": [0.0, 0.0],
        "probed_matrix": [[]],
        "mesh_matrix": [[]]
    })
}

#[gpui::test]
fn a_low_corner_is_named_beside_the_surface_and_read_on_the_map(cx: &mut TestAppContext) {
    let server = Server::with_a_bed_mesh("standby", &mesh("default"));
    let mut bench = Bench::with_the_bed_mesh(cx, &server);

    assert!(bench.shows("bed-surface"));
    assert!(bench.shows("The front left corner is 0.30 mm low."));
    assert!(bench.shows("0.30 mm low"));

    bench.click("Shown as Map");

    assert!(bench.shows("bed-map"));
    assert!(!bench.shows("bed-reading"));

    bench.press("tab right");

    assert!(bench.shows("bed-reading"));

    bench.press("escape");

    assert!(!bench.shows("bed-reading"));

    bench.click("Shown as Numbers");

    assert!(bench.shows("bed-numbers"));
}

#[gpui::test]
fn the_surface_turns_under_the_pointer_and_the_keys_and_comes_back(cx: &mut TestAppContext) {
    let server = Server::with_a_bed_mesh("standby", &mesh("default"));
    let mut bench = Bench::with_the_bed_mesh(cx, &server);

    let first = bench.looked_at();
    let from = bench.window.debug_bounds("bed-surface").unwrap().center();
    let to = from + point(px(40.0), px(0.0));

    bench
        .window
        .simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
    bench
        .window
        .simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
    bench
        .window
        .simulate_mouse_up(to, MouseButton::Left, Modifiers::default());

    let dragged = bench.looked_at();

    assert_eq!(dragged, first.dragged([40.0, 0.0]));

    bench
        .window
        .simulate_mouse_move(from, None, Modifiers::default());

    assert_eq!(bench.looked_at(), dragged);

    bench.press("home");

    assert_eq!(bench.looked_at(), first);

    bench.press("left");

    assert_ne!(bench.looked_at(), first);

    bench.click("First view");

    assert_eq!(bench.looked_at(), first);
}

#[gpui::test]
fn a_reading_that_changes_nothing_shown_draws_nothing_again(cx: &mut TestAppContext) {
    let server = Server::with_a_bed_mesh("standby", &mesh("default"));
    let mut bench = Bench::with_the_bed_mesh(cx, &server);

    bench.warm_the_nozzle(&server, 30.0);

    let before = bench.bed_draws();

    server.report(&json!({"bed_mesh": mesh("default")}));
    bench.warm_the_nozzle(&server, 31.5);

    assert_eq!(bench.bed_draws(), before);

    server.report(&json!({"bed_mesh": mesh("warm")}));
    bench.until("the other profile is loaded", |bench| {
        bench.bed_draws() > before
    });
}

#[gpui::test]
fn profiles_are_loaded_saved_and_removed(cx: &mut TestAppContext) {
    let server = Server::with_a_bed_mesh("standby", &mesh("default"));
    let mut bench = Bench::with_the_bed_mesh(cx, &server);

    assert!(bench.shows("Unload default"));
    assert!(!bench.shows("Load default"));

    bench.click("Load warm");
    bench.until("the profile is asked for", |_| {
        server.heard_of(PROFILE) == ["BED_MESH_PROFILE LOAD=warm"]
    });
    bench.click("Remove warm");

    assert!(bench.question().unwrap().contains("warm"));
    assert_eq!(server.heard_of(PROFILE).len(), 1);

    bench.click("Remove");
    bench.until("the profile is removed", |_| {
        server.heard_of(PROFILE).last().unwrap() == "BED_MESH_PROFILE REMOVE=warm"
    });
    server.report(&json!({"bed_mesh": {"profiles": {"default": {"points": LOW_CORNER}}}}));
    bench.until("its row is gone", |bench| !bench.shows("profile warm"));

    assert!(bench.shows("profile default"));
}

#[gpui::test]
fn the_loaded_mesh_is_saved_under_a_typed_name(cx: &mut TestAppContext) {
    let server = Server::with_a_bed_mesh("standby", &mesh("default"));
    let mut bench = Bench::with_the_bed_mesh(cx, &server);

    bench.click("name of the mesh");
    bench.window.simulate_input("cold plate");
    bench.press("enter");
    bench.until("the mesh is saved", |_| {
        server.heard_of(PROFILE) == ["BED_MESH_PROFILE SAVE=\"cold plate\""]
    });

    assert_eq!(bench.question(), None);
}

#[gpui::test]
fn measuring_is_asked_about_and_tells_how_far_it_is(cx: &mut TestAppContext) {
    let server = Server::with_a_bed_mesh("standby", &mesh("default"));
    let mut bench = Bench::with_the_bed_mesh(cx, &server);

    bench.click("Measure the bed");

    assert!(bench.question().unwrap().contains("Measure the bed?"));
    assert_eq!(server.heard_of(MEASURE), Vec::<String>::new());

    bench.click("Measure");
    bench.until("the measuring is asked for", |_| {
        server.heard("G28\nBED_MESH_CALIBRATE PROFILE=default") == 1
    });
}

#[gpui::test]
fn a_measurement_begun_elsewhere_tells_how_far_it_is_too(cx: &mut TestAppContext) {
    let server = Server::with_a_bed_mesh("printing", &mesh("default"));
    let mut bench = Bench::with_the_bed_mesh(cx, &server);

    server.report(&json!({"bed_mesh": no_mesh()}));
    bench.until("the surface is gone", |bench| !bench.shows("bed-surface"));

    server.say("// Adapted probe count: (3,3)");
    server.say("// probe: at 60.000,60.000 bed will contact at z=0.100000");
    server.say("// probe: at 80.000,60.000 bed will contact at z=0.100000");
    bench.until("the points are counted", |bench| bench.shows("2 points"));

    server.say("// Mesh Bed Leveling Complete");
    server.report(&json!({"bed_mesh": mesh("default")}));
    bench.until("the measuring is over", |bench| !bench.shows("2 points"));
}

#[gpui::test]
fn without_a_loaded_mesh_the_page_says_so_and_keeps_its_profiles(cx: &mut TestAppContext) {
    let server = Server::with_a_bed_mesh("standby", &mesh("default"));
    let mut bench = Bench::with_the_bed_mesh(cx, &server);

    server.report(&json!({"bed_mesh": no_mesh()}));
    bench.until("the surface is gone", |bench| !bench.shows("bed-surface"));

    assert!(bench.shows("Load default"));

    server.report(&json!({"bed_mesh": mesh("default")}));
    bench.until("the surface is back", |bench| bench.shows("bed-surface"));
}

#[gpui::test]
fn during_a_print_nothing_is_sent(cx: &mut TestAppContext) {
    let server = Server::with_a_bed_mesh("printing", &mesh("default"));
    let mut bench = Bench::with_the_bed_mesh(cx, &server);

    bench.click("Load warm");
    bench.click("Measure the bed");

    assert_eq!(bench.question(), None);
    assert_eq!(server.heard_of(PROFILE), Vec::<String>::new());
}

#[test]
fn the_theme_has_a_colour_for_every_shade_of_a_height() {
    assert_eq!(HeightScale::SHADES, HEIGHTS);
}
