use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use leptos::prelude::*;
use serde_json::{Value, json};
use tiller_client::{CameraFeed, CameraSetup, Onlooker, ShownCamera};

use super::{eyes::Eyes, setup::follow_the_setup};
use crate::bench::Bench;

fn camera(uid: &str) -> Value {
    json!({
        "uid": uid, "is_saved": true,
        "settings": {"name": uid, "source": "test_picture"},
        "standing": {
            "phase": "resting", "trouble": null, "viewers": 0, "is_on_trial": false, "running": null
        },
        "best_shown_as": "video",
        "stream_url": format!("/tiller/camera/{uid}?action=stream"),
        "snapshot_url": format!("/tiller/camera/{uid}?action=snapshot"),
        "video_url": format!("/tiller/camera/{uid}/video")
    })
}

fn bench() -> Bench {
    let mut bench = Bench::beside_tillerd(json!({
        "print_stats": {"filename": "", "state": "standby"},
        "extruder": {"temperature": 21.0, "target": 0.0}
    }));

    bench.answers(
        "tiller.cameras.list",
        json!({
            "cameras": [camera("nozzle"), camera("door")], "found": [], "ffmpeg": "7.1",
            "trouble": null
        }),
    );
    bench.answers("server.webcams.list", json!({"webcams": []}));
    bench.answers("tiller.cameras.try", json!({"camera": camera("nozzle")}));
    bench.link.read_cameras();
    bench.answer_everything();
    bench
}

fn eyes() -> Eyes {
    let onlooker = Onlooker {
        plays_video: true,
        ..Onlooker::default()
    };

    Eyes::of(onlooker, Signal::stored(true))
}

fn is_video(camera: Option<&ShownCamera>) -> bool {
    matches!(camera.unwrap().feed, CameraFeed::Video { .. })
}

#[test]
fn a_video_that_did_not_come_falls_back_to_pictures_for_that_camera_alone() {
    let bench = bench();
    let eyes = eyes();

    let [nozzle, door] = ["nozzle", "door"].map(|uid| eyes.follow(uid.to_owned(), bench.link));

    assert!(is_video(nozzle.read_untracked().as_ref()));

    eyes.give_up_the_video_of("nozzle", None);

    assert!(!is_video(nozzle.read_untracked().as_ref()));
    assert!(is_video(door.read_untracked().as_ref()));

    eyes.try_the_video_again("nozzle");

    assert!(is_video(nozzle.read_untracked().as_ref()));

    eyes.play_no_video();

    assert!(!is_video(door.read_untracked().as_ref()));
}

#[test]
fn only_the_camera_in_full_is_watched_and_none_behind_another_tab() {
    let _bench = bench();
    let (is_tab_seen, see_the_tab) = signal(true);
    let eyes = Eyes::of(Onlooker::default(), is_tab_seen.into());
    let watched = |eyes: Eyes| [eyes.may_look(false), eyes.may_look(true)];

    assert!(eyes.may_look(false));

    eyes.show_in_full("nozzle");

    assert_eq!(watched(eyes), [false, true]);

    see_the_tab.set(false);

    assert_eq!(watched(eyes), [false, false]);

    see_the_tab.set(true);
    eyes.show_none_in_full();

    assert!(eyes.may_look(false));
}

#[test]
fn a_temperature_does_not_draw_a_camera_again() {
    let bench = bench();
    let count = Arc::new(AtomicUsize::new(0));
    let first = eyes().follow_the_first(bench.link);
    let drawn = Memo::new({
        let count = count.clone();

        move |_| {
            first.track();
            count.fetch_add(1, Ordering::Relaxed)
        }
    });

    assert_eq!(first.read_untracked().as_ref().unwrap().uid, "nozzle");

    drawn.get_untracked();

    let before = count.load(Ordering::Relaxed);

    bench.report(&json!({"extruder": {"temperature": 190.0}}));
    drawn.get_untracked();

    assert_eq!(count.load(Ordering::Relaxed), before);
}

#[test]
fn a_setting_that_is_turned_is_tried_and_taken_back_when_the_page_is_left() {
    let bench = bench();
    let setup = follow_the_setup(bench.link);

    assert_eq!(setup.get_untracked(), None);

    bench.link.set_up_a_camera("nozzle");
    bench.answer_everything();

    let mirror = setup
        .get_untracked()
        .unwrap()
        .first
        .into_iter()
        .find(|setting| setting.key == "mirror_across")
        .unwrap();

    bench.link.press(&mirror.turned(true).unwrap());

    assert!(setup.get_untracked().unwrap().is_changed);
    assert_eq!(bench.answer_everything()[0].0, "tiller.cameras.try");
    assert!(
        bench
            .link
            .read(|session| session.offer(&CameraSetup::keep()).is_offered())
    );

    bench.link.leave_the_camera_settings();

    assert_eq!(bench.answer_everything()[0].0, "tiller.cameras.end_trial");
    assert_eq!(setup.get_untracked(), None);
}
