use serde_json::{Value, json};
use tiller_client::{Action, HeightScale, Measuring, MeshDeed, ProbeWay, Session};
use tiller_theme::HEIGHTS;

use super::{measure::follow_the_measuring, profiles::follow_the_profiles, *};
use crate::{bench::Bench, controls::Controls};

const LOW_CORNER: [[f64; 3]; 3] = [[-0.3, 0.0, 0.0], [0.0, 0.0, 0.01], [0.0, 0.01, 0.02]];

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

fn printer() -> Value {
    json!({
        "print_stats": {"filename": "", "state": "standby"},
        "toolhead": {"homed_axes": "xyz", "extruder": "extruder"},
        "heater_bed": {"temperature": 22.0, "target": 0.0},
        "probe": {"last_query": false},
        "configfile": {
            "settings": {"bed_mesh": {
                "mesh_min": [10.0, 10.0],
                "mesh_max": [210.0, 210.0],
                "probe_count": [3, 3]
            }},
            "save_config_pending": false,
            "save_config_pending_items": {}
        },
        "bed_mesh": mesh("default")
    })
}

fn count<T: Clone + PartialEq + Send + Sync + 'static>(memo: Memo<T>) -> Memo<u32> {
    memo.with_untracked(|_| ());

    Memo::new(move |runs: Option<&u32>| {
        memo.with(|_| ());
        runs.map_or(0, |runs| runs + 1)
    })
}

fn sent(bench: &Bench) -> Vec<Value> {
    bench
        .answer_everything()
        .into_iter()
        .map(|(_, params)| params["script"].clone())
        .collect()
}

#[test]
fn a_reading_that_changes_nothing_shown_draws_nothing_again() {
    let bench = Bench::with(printer());

    let shape = count(follow_the_shape(bench.link));
    let blank = count(follow_the_blank(bench.link));
    let profiles = count(follow_the_profiles(bench.link));

    let counts = || [shape, blank, profiles].map(|count| count.get_untracked());

    assert_eq!(counts(), [0, 0, 0]);

    bench.report(&json!({"heater_bed": {"temperature": 22.4}}));
    bench.report(&json!({"bed_mesh": mesh("default")}));
    bench.report(&json!({"toolhead": {"homed_axes": "xy"}}));

    assert_eq!(counts(), [0, 0, 0]);

    bench.report(&json!({"bed_mesh": mesh("warm")}));

    assert_eq!(counts(), [1, 0, 1]);
}

#[test]
fn the_shape_gives_way_to_words_when_the_mesh_is_unloaded_and_comes_back() {
    let bench = Bench::with(printer());

    let shape = follow_the_shape(bench.link);
    let blank = follow_the_blank(bench.link);

    assert!(shape.get_untracked().is_some());
    assert_eq!(blank.get_untracked(), None);

    bench.report(&json!({"bed_mesh": no_mesh()}));

    assert_eq!(shape.get_untracked(), None);
    assert_eq!(blank.get_untracked().unwrap().title, "No mesh is loaded");

    bench.report(&json!({"bed_mesh": mesh("default")}));

    assert!(shape.get_untracked().is_some());
    assert_eq!(blank.get_untracked(), None);
}

#[test]
fn a_lost_connection_keeps_the_shape_and_refuses_the_rest() {
    let bench = Bench::with(printer());

    let shape = follow_the_shape(bench.link);
    let profiles = follow_the_profiles(bench.link);

    bench.link.change(Session::closed);

    assert!(shape.get_untracked().unwrap().is_old);
    assert_eq!(profiles.get_untracked().profiles.len(), 2);
    assert!(bench.link.read(Measuring::refusal).is_some());
}

#[test]
fn a_measurement_is_asked_about_and_then_tells_how_far_it_is() {
    let bench = Bench::with(printer());
    let controls = Controls::new(bench.link);

    let measuring = follow_the_measuring(bench.link);
    let blank = follow_the_blank(bench.link);
    let words = move || {
        measuring
            .get_untracked()
            .map(|Measuring { words, .. }| words)
    };

    controls.press(
        &Action::Mesh(MeshDeed::Measure {
            profile: "default".to_owned(),
            way: ProbeWay::Usual,
        }),
        RwSignal::new(None),
    );

    assert_eq!(controls.question().unwrap().title, "Measure the bed?");
    assert_eq!(words(), None);

    controls.answer_yes();
    bench.report(&json!({"bed_mesh": no_mesh()}));

    assert_eq!(words().unwrap(), "Getting to the first point");

    bench.hear(&json!({
        "jsonrpc": "2.0",
        "method": "notify_gcode_response",
        "params": ["// probe: at 10.000,10.000 bed will contact at z=-0.300000"]
    }));

    assert_eq!(words().unwrap(), "1 of 9 points");
    assert_eq!(blank.get_untracked().unwrap().words, "1 of 9 points.");
    assert_eq!(sent(&bench), ["BED_MESH_CALIBRATE PROFILE=default"]);
    assert_eq!(words(), None);
    assert_eq!(blank.get_untracked().unwrap().title, "No mesh is loaded");
}

#[test]
fn a_measurement_begun_elsewhere_tells_how_far_it_is_too() {
    let bench = Bench::with(printer());

    let measuring = follow_the_measuring(bench.link);
    let blank = follow_the_blank(bench.link);

    bench.report(&json!({"bed_mesh": no_mesh()}));

    for line in [
        "// Adapted probe count: (3,3)",
        "// probe: at 60.000,60.000 bed will contact at z=0.100000",
        "// probe: at 80.000,60.000 bed will contact at z=0.100000",
    ] {
        bench.hear(&json!({
            "jsonrpc": "2.0",
            "method": "notify_gcode_response",
            "params": [line]
        }));
    }

    let told = measuring.get_untracked().unwrap();

    assert_eq!((told.words.as_str(), told.share), ("2 points", None));
    assert_eq!(blank.get_untracked().unwrap().words, "2 points.");
}

#[test]
fn a_profile_is_loaded_and_saved_at_once_and_removed_after_a_yes() {
    let bench = Bench::with(printer());
    let controls = Controls::new(bench.link);

    let warm = follow_the_profiles(bench.link).get_untracked().profiles[1].clone();
    let save = Action::Mesh(MeshDeed::SaveAs {
        profile: "cold".to_owned(),
    });

    controls.press(&warm.load, RwSignal::new(None));
    controls.press(&save, RwSignal::new(None));

    assert_eq!(
        sent(&bench),
        ["BED_MESH_PROFILE LOAD=warm", "BED_MESH_PROFILE SAVE=cold"]
    );

    controls.press(&warm.remove, RwSignal::new(None));

    assert_eq!(sent(&bench), Vec::<Value>::new());

    controls.answer_yes();

    assert_eq!(sent(&bench), ["BED_MESH_PROFILE REMOVE=warm"]);
}

#[test]
fn the_theme_has_a_colour_for_every_shade_of_a_height() {
    assert_eq!(HeightScale::SHADES, HEIGHTS);
}

#[test]
fn manual_probe_card_and_bar_draw_names_roles_and_send_without_asking() {
    let bench = Bench::with(printer());
    let controls = Controls::new(bench.link);

    provide_context(bench.link);
    provide_context(controls);

    bench.report(&json!({
        "manual_probe": {
            "is_active": true,
            "z_position": 0.125,
            "z_position_lower": 0.05,
            "z_position_upper": 0.2
        }
    }));

    let card_html = view! { <super::by_hand::ByHandCard /> }.to_html();
    let bar_html = view! {
        <crate::by_hand_bar::ByHandBar route=Signal::stored(crate::routes::Route::Page(tiller_client::Page::Dashboard)) />
    }
    .to_html();
    let hidden_bar_html = view! {
        <crate::by_hand_bar::ByHandBar route=Signal::stored(crate::routes::Route::Page(tiller_client::Page::BedMesh)) />
    }
    .to_html();

    assert!(card_html.contains("Manual Z probe"));
    assert!(card_html.contains("0.125 mm"));
    assert!(card_html.contains("0.050 mm"));
    assert!(card_html.contains("0.200 mm"));
    assert!(card_html.contains("role=\"group\""));
    assert!(card_html.contains("role=\"status\""));
    assert!(card_html.contains("Lower nozzle by 0.1 mm"));
    assert!(card_html.contains("Raise nozzle by 0.05 mm"));
    assert!(card_html.contains("Move halfway down toward 0.050 mm"));
    assert!(card_html.contains("Accept the current Z height"));
    assert!(card_html.contains("Abort the manual Z probe"));

    assert!(bar_html.contains("Manual Z probe · 0.125 mm"));
    assert!(bar_html.contains("Open bed mesh"));
    assert!(!hidden_bar_html.contains("Open bed mesh"));

    controls.press(
        &Action::ByHand(tiller_client::ByHandDeed::Move { millimetres: -0.1 }),
        RwSignal::new(None),
    );
    controls.press(
        &Action::ByHand(tiller_client::ByHandDeed::Bisect(
            tiller_client::Bisect::DownHalf,
        )),
        RwSignal::new(None),
    );

    assert_eq!(controls.question(), None);
    assert_eq!(sent(&bench), ["TESTZ Z=-0.1", "TESTZ Z=-"]);
}
