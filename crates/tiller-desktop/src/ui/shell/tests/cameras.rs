mod webrtc;

use std::{fs, time::Duration};

use gpui::{Entity, TestAppContext, TestBackgroundExecutorExt as _, WindowVisibility, px, size};
use serde_json::json;
use tiller_client::CameraStand;

use super::{
    Bench,
    pretend_cameras::{Manner, PretendCameras, camera, webcam},
    server::Server,
    sight::{MOST_STOPS, assert_in_sight},
    signing_in::Way,
};
use crate::{
    browser::Opened,
    cameras::test_pictures::SIZE,
    test_folder,
    ui::{
        SMALLEST,
        pages::{Cameras, LivePicture, OneCamera, Tile},
    },
};

const NOZZLE: &str = "What the camera nozzle sees";
const LONGER_THAN_ANY_NAP: Duration = Duration::from_secs(20);
const LONGER_THAN_A_VIDEO_NEEDS: Duration = Duration::from_secs(26);
const TRY: &str = "tiller.cameras.try";
const SAVE: &str = "tiller.cameras.save";
const MANY_PICTURES: usize = 40;

#[derive(Default)]
struct Reached {
    among_the_settings: usize,
    on_the_picture: usize,
}

fn pictures_of(uids: &[&str]) -> PretendCameras {
    PretendCameras::of(uids.iter().map(|uid| camera(uid, "pictures")).collect())
}

fn stream(uid: &str) -> String {
    format!("/tiller/camera/{uid}?action=stream")
}

fn video(uid: &str) -> String {
    format!("/tiller/camera/{uid}/video")
}

impl Bench {
    fn with_the_cameras(cx: &mut TestAppContext, server: &Server) -> Self {
        let mut bench = Self::live(cx, server);

        bench.click("cameras");
        bench.until("the cameras are read", |bench| {
            bench.shows("card Put a camera on")
        });
        bench
    }

    fn is_asked_where_to_save_with(&mut self, button: &'static str) {
        self.until("it asks where to save it", |bench| {
            bench.click_if_still_shown(button) && bench.window.platform().did_prompt_for_new_path()
        });
    }

    fn cameras(&self) -> Entity<Cameras> {
        self.window.read(|cx| {
            let page = self.shell.read(cx).page.clone().unwrap();

            page.read(cx).cameras().unwrap().clone()
        })
    }

    fn opens_the_settings(&mut self, button: &'static str) {
        self.until("the settings of the camera are open", |bench| {
            bench.has_a_camera_open() || {
                bench.click_if_still_shown(button);
                bench.has_a_camera_open()
            }
        });
    }

    fn has_a_camera_open(&self) -> bool {
        self.window.read(|cx| {
            let page = self.shell.read(cx).page.clone();

            page.is_some_and(|page| page.read(cx).camera().is_some())
        })
    }

    fn one_camera(&self) -> Entity<OneCamera> {
        self.window.read(|cx| {
            let page = self.shell.read(cx).page.clone().unwrap();

            page.read(cx).camera().unwrap().clone()
        })
    }

    fn tile(&self, uid: &str) -> Entity<Tile> {
        let cameras = self.cameras();

        self.window.read(|cx| {
            cameras
                .read(cx)
                .tiles()
                .into_iter()
                .find(|tile| tile.read(cx).uid == uid)
                .unwrap()
        })
    }

    fn picture(&self, uid: &str) -> Entity<LivePicture> {
        let tile = self.tile(uid);

        self.window.read(|cx| tile.read(cx).picture.clone())
    }

    fn picture_on_the_dashboard(&self) -> Option<Entity<LivePicture>> {
        self.window.read(|cx| {
            let page = self.shell.read(cx).page.clone()?;
            let card = page.read(cx).dashboard()?.read(cx).camera().clone();
            let tile = card.read(cx).tile()?.clone();

            Some(tile.read(cx).picture.clone())
        })
    }

    fn picture_beside_its_settings(&self) -> Entity<LivePicture> {
        let page = self.one_camera();

        self.window.read(|cx| {
            let seen = page.read(cx).seen().clone();

            seen.read(cx).picture.clone()
        })
    }

    fn goes_round_beside_the_picture(&mut self, keys: &'static str) -> Reached {
        self.tab_to_the_next(keys);

        let first = self.window.update(|window, cx| window.focused(cx));
        let mut reached = Reached::default();

        for _ in 0..MOST_STOPS {
            let before = self.page_scroll().offset();
            let control = self.tab_to_the_next(keys);
            let view = self.bounds_of("page-area");
            let picture = self.bounds_of("camera and its picture");
            let is_on_the_picture =
                ["Keep", "Take back"].map(|own| self.bounds_of(own).contains(&control.center()));

            if control.center().x >= view.left() && !self.focus_is_in_the_header() {
                assert_in_sight(control, view);

                if is_on_the_picture.contains(&true) {
                    assert_eq!(self.page_scroll().offset(), before);

                    reached.on_the_picture += 1;
                } else {
                    assert!(
                        !control.intersects(&picture),
                        "{control:?} is under {picture:?} after {keys}"
                    );

                    reached.among_the_settings += 1;
                }
            }

            if self.window.update(|window, cx| window.focused(cx)) == first {
                return reached;
            }
        }

        panic!("Tab never came round");
    }

    fn news_beside_the_settings(&self) -> String {
        let page = self.one_camera();

        self.window.read(|cx| {
            let seen = page.read(cx).seen().clone();

            seen.read(cx).news()
        })
    }

    fn is_seen(&mut self, picture: &Entity<LivePicture>) -> bool {
        self.window
            .read(|cx| picture.read(cx).stand() == CameraStand::Seen)
    }

    fn says(&mut self, picture: &Entity<LivePicture>) -> String {
        self.window.read(|cx| picture.read(cx).says())
    }

    fn size_of_the_picture(&mut self, picture: &Entity<LivePicture>) -> Option<(i32, i32)> {
        self.window.read(|cx| {
            let size = picture.read(cx).image()?.size(0);

            Some((size.width.0, size.height.0))
        })
    }

    pub(super) fn until_it_is_seen(&mut self, uid: &str) {
        let picture = self.picture(uid);

        self.until("the picture is seen", |bench| bench.is_seen(&picture));
    }

    fn time_passes(&mut self, time: Duration) {
        self.window.executor().advance_clock(time);
        self.settle();
    }

    fn take_a_picture(&mut self, cameras: &PretendCameras, uid: &str) {
        let picture = self.picture(uid);
        let hung = |bench: &mut Self| bench.window.read(|cx| picture.read(cx).ever_hung.len());
        let before = hung(self);

        cameras.takes_a_picture(uid);
        self.until("the next picture is seen", |bench| hung(bench) > before);
    }
}

fn is_watched(cameras: &PretendCameras, wanted: &[String]) -> bool {
    cameras.watched() == wanted
}

#[gpui::test]
fn a_camera_that_is_plugged_in_is_put_on_with_one_press_and_seen(cx: &mut TestAppContext) {
    let cameras = pictures_of(&[]);

    cameras.finds("HD Webcam");

    let server = Server::that_shows(&cameras);
    let mut bench = Bench::with_the_cameras(cx, &server);

    assert!(bench.shows("Put on Test picture"));

    bench.click("Put on HD Webcam");
    bench.until("it has a tile", |bench| bench.shows("card Webcam"));
    bench.until_it_is_seen("added");

    let picture = bench.picture("added");

    assert_eq!(
        bench.size_of_the_picture(&picture),
        Some((
            i32::try_from(SIZE.0).unwrap(),
            i32::try_from(SIZE.1).unwrap()
        ))
    );
    assert!(!bench.shows("Put on HD Webcam"));
}

#[gpui::test]
fn a_changed_setting_is_seen_before_it_is_kept_and_taken_back_on_leaving(cx: &mut TestAppContext) {
    let cameras = pictures_of(&["nozzle"]);
    let server = Server::that_shows(&cameras);
    let mut bench = Bench::with_the_cameras(cx, &server);

    bench.opens_the_settings("Settings of nozzle");

    let picture = bench.picture_beside_its_settings();

    bench.until("it is seen beside its settings", |bench| {
        bench.is_seen(&picture)
    });

    let before = bench.news_beside_the_settings();

    bench.click("Turned by 90°");
    bench.until("the change is tried", |_| server.heard(TRY) == 1);
    cameras.takes_a_picture("nozzle");
    bench.until("the picture stands on its side", |bench| {
        bench.size_of_the_picture(&picture) == Some((48, 64))
    });

    assert_ne!(bench.news_beside_the_settings(), before);
    assert_eq!(server.heard(SAVE), 0);

    bench.click("Keep");
    bench.until("it is kept", |_| {
        cameras.settings_of("nozzle")["rotation"] == json!(90)
    });

    bench.click("Swap left and right");
    bench.until("another change is tried", |_| server.heard(TRY) == 2);
    bench.click("← All cameras");
    bench.until("the trial is ended", |_| {
        server.heard("tiller.cameras.end_trial") == 1
    });

    assert_eq!(server.heard(SAVE), 1);
    assert!(bench.shows("card nozzle"));
}

#[gpui::test]
fn a_camera_is_removed_only_after_a_yes(cx: &mut TestAppContext) {
    let cameras = pictures_of(&["nozzle"]);
    let server = Server::that_shows(&cameras);
    let mut bench = Bench::with_the_cameras(cx, &server);

    bench.window.simulate_resize(size(px(1280.0), px(2400.0)));
    bench.opens_the_settings("Settings of nozzle");
    bench.until("its settings are read", |bench| bench.shows("Remove"));
    bench.click("Remove");

    assert_eq!(bench.question().as_deref(), Some("Remove nozzle?"));
    assert_eq!(server.heard("tiller.cameras.delete"), 0);

    bench.press("escape");

    assert!(bench.shows("Swap left and right"));
}

#[gpui::test]
fn a_stream_that_breaks_says_so_and_is_tried_again(cx: &mut TestAppContext) {
    let cameras = pictures_of(&["nozzle"]);
    let server = Server::that_shows(&cameras);
    let mut bench = Bench::with_the_cameras(cx, &server);

    let picture = bench.picture("nozzle");

    bench.until_it_is_seen("nozzle");
    cameras.behaves("nozzle", Manner::Broken);
    cameras.breaks_off("nozzle");
    bench.until("it says so", |bench| {
        bench.says(&picture) == "The picture does not come. It is tried again."
    });

    assert!(bench.size_of_the_picture(&picture).is_none());

    bench.time_passes(LONGER_THAN_ANY_NAP);

    assert!(!bench.is_seen(&picture));

    cameras.behaves("nozzle", Manner::Fine);
    bench.until("it is there again", |bench| {
        bench.time_passes(LONGER_THAN_ANY_NAP);
        bench.is_seen(&picture)
    });
}

#[gpui::test]
fn the_video_is_played_and_the_newest_picture_shown(cx: &mut TestAppContext) {
    let cameras = PretendCameras::of(vec![camera("nozzle", "video")]);
    let server = Server::that_shows(&cameras);
    let mut bench = Bench::with_the_cameras(cx, &server);

    let picture = bench.picture("nozzle");

    bench.until("the last picture of the film is seen", |bench| {
        bench.window.read(|cx| {
            let image = picture.read(cx).image().cloned();

            image.is_some_and(|image| {
                let bgra = image.as_bytes(0).unwrap();

                bgra[0] > 200 && bgra[2] < 60
            })
        })
    });

    assert!(is_watched(&cameras, &[video("nozzle")]));
}

#[gpui::test]
fn a_video_of_an_unknown_kind_falls_back_to_pictures_with_its_reason(cx: &mut TestAppContext) {
    let cameras = PretendCameras::of(vec![camera("nozzle", "video")]);

    cameras.behaves("nozzle", Manner::OfAnUnknownKind);

    let server = Server::that_shows(&cameras);
    let mut bench = Bench::with_the_cameras(cx, &server);

    bench.until("pictures are watched instead", |_| {
        is_watched(&cameras, &[stream("nozzle")])
    });
    bench.until_it_is_seen("nozzle");

    assert!(bench.shows("Shown as pictures. Its kind of video cannot be played here."));
}

#[gpui::test]
fn a_video_that_never_moves_falls_back_to_pictures(cx: &mut TestAppContext) {
    let cameras = PretendCameras::of(vec![camera("nozzle", "video")]);

    cameras.behaves("nozzle", Manner::Mute);

    let server = Server::that_shows(&cameras);
    let mut bench = Bench::with_the_cameras(cx, &server);

    bench.until("the video is asked for", |_| {
        is_watched(&cameras, &[video("nozzle")])
    });
    bench.time_passes(LONGER_THAN_A_VIDEO_NEEDS);
    bench.until("pictures are asked for instead", |_| {
        is_watched(&cameras, &[stream("nozzle")])
    });

    assert!(bench.shows("Shown as pictures. Its video did not arrive."));
}

#[gpui::test]
fn trouble_told_while_no_picture_came_ends_the_video(cx: &mut TestAppContext) {
    let cameras = PretendCameras::of(vec![camera("nozzle", "video")]);

    cameras.behaves("nozzle", Manner::Mute);

    let server = Server::that_shows(&cameras);
    let mut bench = Bench::with_the_cameras(cx, &server);

    bench.until("the video is asked for", |_| {
        is_watched(&cameras, &[video("nozzle")])
    });
    server.tell(
        "notify_tiller_cameras_changed",
        &cameras.is_live_with("nozzle", Some("no encoder works")),
    );
    bench.until("pictures are asked for instead", |_| {
        is_watched(&cameras, &[stream("nozzle")])
    });

    assert!(bench.shows("No encoder works."));
}

#[gpui::test]
fn a_camera_is_watched_only_while_it_can_be_seen(cx: &mut TestAppContext) {
    let cameras = pictures_of(&["back", "front"]);
    let server = Server::that_shows(&cameras);
    let mut bench = Bench::with_the_cameras(cx, &server);
    let both = [stream("back"), stream("front")];

    bench.until("both are watched", |_| is_watched(&cameras, &both));

    bench.window.simulate_resize(size(px(700.0), px(400.0)));
    bench.until("only the one in sight is watched", |_| {
        is_watched(&cameras, &both[..1])
    });

    bench.window.simulate_resize(size(px(1280.0), px(800.0)));
    bench.until("both are in sight again", |_| is_watched(&cameras, &both));

    bench
        .window
        .simulate_visibility_change(WindowVisibility::Hidden);
    bench.until("none is watched behind other windows", |_| {
        is_watched(&cameras, &[])
    });

    bench
        .window
        .simulate_visibility_change(WindowVisibility::Visible);
    bench.until("both are watched again", |_| is_watched(&cameras, &both));

    bench.click("console");
    bench.until("none is watched on another page", |_| {
        is_watched(&cameras, &[])
    });
}

#[gpui::test]
fn in_full_size_it_alone_is_watched_and_the_stop_stays_in_reach(cx: &mut TestAppContext) {
    let cameras = pictures_of(&["back", "front"]);
    let server = Server::that_shows(&cameras);
    let mut bench = Bench::with_the_cameras(cx, &server);

    bench.until_it_is_seen("back");
    bench.click("Full size, back");
    bench.window.simulate_resize(size(px(720.0), px(560.0)));
    bench.until("only the one in full is watched", |_| {
        is_watched(&cameras, &[stream("back")])
    });

    assert_eq!(bench.question().as_deref(), Some("back"));

    let dialog = bench.window.debug_bounds("dialog").unwrap();

    assert!(dialog.bottom() <= px(560.0));

    bench.click("emergency-stop");
    bench.until("the stop is heard", |_| {
        server.heard("printer.emergency_stop") == 1
    });
    bench.click("Close");
    bench.window.simulate_resize(size(px(1280.0), px(800.0)));
    bench.until("both are watched again", |_| {
        is_watched(&cameras, &[stream("back"), stream("front")])
    });
}

#[gpui::test]
fn a_picture_draws_its_own_tile_alone_and_leaves_no_old_one_behind(cx: &mut TestAppContext) {
    let cameras = pictures_of(&["back", "front"]);
    let server = Server::that_shows(&cameras);
    let mut bench = Bench::with_the_cameras(cx, &server);

    bench.until_it_is_seen("back");
    bench.until_it_is_seen("front");
    bench.take_a_picture(&cameras, "back");

    let [back, front] = ["back", "front"].map(|uid| bench.tile(uid));
    let picture_behind = bench.picture("front");

    let draws = |bench: &mut Bench| {
        bench.window.read(|cx| {
            (
                front.read(cx).times_drawn,
                picture_behind.read(cx).times_drawn,
                back.read(cx).times_drawn,
            )
        })
    };
    let (tile_before, picture_before, own_before) = draws(&mut bench);

    for _ in 0..MANY_PICTURES {
        bench.take_a_picture(&cameras, "back");
    }

    let (tile_after, picture_after, own_after) = draws(&mut bench);

    assert_eq!(
        (tile_after, picture_after),
        (tile_before, picture_before),
        "the other tile was drawn"
    );
    assert!(own_after >= own_before + MANY_PICTURES);

    bench.settle();

    let picture = bench.picture("back");
    let (hung, left) = bench.window.read(|cx| {
        let ever_hung = &picture.read(cx).ever_hung;
        let left = ever_hung.iter().filter(|image| image.strong_count() > 0);

        (ever_hung.len(), left.count())
    });

    assert!(hung > MANY_PICTURES);
    assert_eq!(left, 1);
}

#[gpui::test]
fn the_first_camera_stands_on_the_dashboard_and_rests_while_it_is_arranged(
    cx: &mut TestAppContext,
) {
    let cameras = pictures_of(&["nozzle", "door"]);
    let server = Server::that_shows(&cameras);
    let mut bench = Bench::live(cx, &server);

    bench.until("the first is watched", |_| {
        is_watched(&cameras, &[stream("nozzle")])
    });

    let picture = bench.picture_on_the_dashboard().unwrap();

    bench.until("it is seen", |bench| bench.is_seen(&picture));
    bench.window.simulate_resize(size(px(1280.0), px(2400.0)));
    bench.settle();
    bench.click("Arrange the dashboard");
    bench.until("it is not watched while nobody sees it", |bench| {
        cameras.takes_a_picture("nozzle");
        bench.time_passes(Duration::from_secs(1));
        is_watched(&cameras, &[])
    });

    bench.click("Done");
    bench.until("it is watched again", |_| {
        is_watched(&cameras, &[stream("nozzle")])
    });
    bench.click("All cameras");

    assert!(bench.shows("card Put a camera on"));
}

#[gpui::test]
fn behind_a_login_each_picture_brings_a_token_and_another_host_gets_none(cx: &mut TestAppContext) {
    let elsewhere = pictures_of(&[]);
    let streamer = Server::that_shows(&elsewhere);
    let address = format!("http://{}", streamer.address());

    let cameras = pictures_of(&["nozzle"]);

    cameras.beside(webcam(
        "door",
        &format!("{address}/door/?action=stream"),
        &format!("{address}/door/?action=snapshot"),
    ));

    let server = Server::that_shows(&cameras);

    server.force_logins();

    let mut bench = Bench::signed_in(cx, &server, Way::User);

    bench.click("cameras");
    bench.until("the cameras are read", |bench| bench.shows("card door"));
    bench.until_it_is_seen("nozzle");
    bench.until_it_is_seen("door");

    assert!(cameras.heads().iter().all(|head| head.contains("token=")));
    assert_eq!(server.pictures_refused(), 0);

    let asked_elsewhere = elsewhere.heads();

    assert_ne!(asked_elsewhere, Vec::<String>::new());

    for head in asked_elsewhere {
        let head = head.to_lowercase();

        assert!(!head.contains("token") && !head.contains("cookie") && !head.contains("api-key"));
    }

    bench.click("Open its picture, door");

    assert!(bench.window.read(|cx| {
        let Opened(page) = cx.global::<Opened>();

        page.contains("/door/?action=snapshot")
    }));
}

#[gpui::test]
fn a_snapshot_is_saved_where_it_was_asked_to(cx: &mut TestAppContext) {
    let cameras = pictures_of(&["nozzle"]);
    let server = Server::that_shows(&cameras);
    let folder = test_folder::that_outlives_the_app(cx);
    let into = folder.path().join("nozzle.jpg");
    let mut bench = Bench::with_the_cameras(cx, &server);

    bench.is_asked_where_to_save_with("Take a snapshot, nozzle");
    bench
        .window
        .platform()
        .simulate_new_path_selection(|_| Some(into.clone()));
    bench.until("it is there", |_| {
        fs::read(&into).is_ok_and(|bytes| bytes == crate::cameras::test_pictures::RED_JPEG)
    });

    cameras.behaves("nozzle", Manner::Broken);
    bench.is_asked_where_to_save_with("Take a snapshot, nozzle");
    bench
        .window
        .platform()
        .simulate_new_path_selection(|_| Some(folder.path().join("another.jpg")));
    bench.until("a failure is told", |bench| bench.shows("toast"));
}

#[gpui::test]
fn a_camera_on_the_network_is_put_on_with_its_address(cx: &mut TestAppContext) {
    let cameras = pictures_of(&[]);
    let server = Server::that_shows(&cameras);
    let mut bench = Bench::with_the_cameras(cx, &server);

    bench.click("Network camera");
    bench.press("enter");

    assert_eq!(server.heard("tiller.cameras.add"), 0);

    bench.window.simulate_input("rtsp://192.168.1.30/live");
    bench.press("enter");
    bench.until("it has a tile", |bench| bench.shows("card Webcam"));

    assert_eq!(bench.question(), None);
    assert_eq!(
        cameras.settings_of("added")["source"]["network"]["address"],
        json!("rtsp://192.168.1.30/live")
    );
}

#[gpui::test]
fn the_picture_stays_in_view_while_its_settings_are_scrolled(cx: &mut TestAppContext) {
    let cameras = pictures_of(&["nozzle"]);
    let server = Server::that_shows(&cameras);
    let mut bench = Bench::with_the_cameras(cx, &server);

    bench.opens_the_settings("Settings of nozzle");
    bench.window.simulate_resize(size(px(720.0), px(560.0)));
    bench.until("its settings are read", |bench| {
        bench.shows("Swap left and right")
    });

    let picture = bench.picture_beside_its_settings();

    bench.until("it is seen", |bench| bench.is_seen(&picture));

    let before = bench.window.debug_bounds(NOZZLE).unwrap();

    bench.window.simulate_event(gpui::ScrollEvent {
        position: before.center(),
        delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.0), px(-600.0))),
        ..Default::default()
    });
    bench.settle();

    let after = bench.window.debug_bounds(NOZZLE).unwrap();

    assert!(after.top() < before.top());
    assert!(after.top() > px(40.0), "{after:?}");
    assert!(bench.is_seen(&picture));
}

#[gpui::test]
fn tab_through_a_cameras_settings_leaves_each_control_in_sight_and_none_under_the_picture(
    cx: &mut TestAppContext,
) {
    let cameras = pictures_of(&["nozzle"]);
    let server = Server::that_shows(&cameras);
    let mut bench = Bench::with_the_cameras(cx, &server);

    bench.window.simulate_resize(size(px(1000.0), px(2600.0)));
    bench.opens_the_settings("Settings of nozzle");
    bench.until("its settings are read", |bench| {
        bench.shows("Swap left and right")
    });

    for fold in [
        "Pictures and what the camera sends",
        "How the video is made",
        "Light, focus and exposure",
    ] {
        bench.click(fold);
    }

    for window in [SMALLEST, size(px(1280.0), px(560.0))] {
        bench.window.simulate_resize(window);
        bench.settle();

        assert!(bench.page_scroll().max_offset().y > px(500.0));

        for keys in ["tab", "shift-tab"] {
            let reached = bench.goes_round_beside_the_picture(keys);

            assert_eq!(reached.on_the_picture, 2, "{keys} at {window:?}");
            assert!(reached.among_the_settings > 12, "{keys} at {window:?}");
        }
    }
}

#[gpui::test]
fn escape_closes_the_full_size_after_the_stop_was_clicked_beside_it(cx: &mut TestAppContext) {
    let cameras = pictures_of(&["back", "front"]);
    let server = Server::that_shows(&cameras);
    let mut bench = Bench::with_the_cameras(cx, &server);

    bench.until_it_is_seen("back");
    bench.click("Full size, back");

    assert_eq!(bench.question().as_deref(), Some("back"));

    bench.click("emergency-stop");
    bench.press("escape");

    assert_eq!(bench.question(), None);

    bench.until("both are watched again", |_| {
        is_watched(&cameras, &[stream("back"), stream("front")])
    });
    bench.until_nothing_is_asked_any_more(&server);

    assert_eq!(server.heard("printer.emergency_stop"), 1);
}
