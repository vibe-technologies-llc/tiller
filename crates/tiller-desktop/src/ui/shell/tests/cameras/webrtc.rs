use std::{net::Ipv4Addr, time::Duration};

use gpui::{Entity, TestAppContext, WindowVisibility, px, size};
use tiller_client::{CameraStand, Onlooker};
use tiller_link::{PretendStreamer, StreamerManner};

use super::{super::pretend_cameras::SIGNALS_BELOW, *};

const NOTICED_WITHIN: Duration = Duration::from_secs(20);
const NO_WAY: &str = "Shown as single pictures. Its video finds no way here, which is usual away \
                      from home.";
const NOT_GIVEN: &str =
    "Shown as single pictures. Its streamer cannot be reached or does not give it.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Colour {
    Red,
    Blue,
}

struct Kind {
    service: &'static str,
    path: &'static str,
}

const KINDS: [Kind; 3] = [
    Kind {
        service: "webrtc-camerastreamer",
        path: PretendStreamer::CAMERA_STREAMER,
    },
    Kind {
        service: "webrtc-go2rtc",
        path: PretendStreamer::GO2RTC,
    },
    Kind {
        service: "webrtc-mediamtx",
        path: PretendStreamer::MEDIAMTX,
    },
];

const WHEP: &Kind = &KINDS[2];

fn streamer() -> PretendStreamer {
    PretendStreamer::start(Ipv4Addr::LOCALHOST.into())
}

fn speaks(kind: &Kind, stream: &str, still: &str) -> PretendCameras {
    let cameras = pictures_of(&[]);
    let mut speaks = webcam("bed", stream, still);

    speaks["service"] = json!(kind.service);
    cameras.beside(speaks);
    cameras
}

fn said(streamer: &PretendStreamer, verb: &str) -> usize {
    let lines = streamer.lines_heard();

    lines.iter().filter(|line| line.starts_with(verb)).count()
}

fn begun(streamer: &PretendStreamer) -> usize {
    said(streamer, "POST ")
}

fn ended(streamer: &PretendStreamer) -> usize {
    said(streamer, "DELETE ")
}

fn still_of(server: &Server) -> String {
    format!("http://{}/door/?action=snapshot", server.address())
}

impl Bench {
    fn colour_of(&mut self, picture: &Entity<LivePicture>) -> Option<Colour> {
        self.window.read(|cx| {
            let image = picture.read(cx).image()?;
            let bgra = image.as_bytes(0)?;

            match (bgra[0], bgra[2]) {
                (..60, 200..) => Some(Colour::Red),
                (200.., ..60) => Some(Colour::Blue),
                _ => None,
            }
        })
    }

    fn until_it_is(&mut self, picture: &Entity<LivePicture>, colour: Colour) {
        self.until("it is seen in its colour", |bench| {
            bench.colour_of(picture) == Some(colour)
        });
    }
}

#[gpui::test]
fn a_camera_of_each_kind_is_seen_in_its_colours_and_left_with_its_page(cx: &mut TestAppContext) {
    for kind in &KINDS {
        let streamer = streamer();

        let server = Server::that_shows(&speaks(kind, &streamer.at(kind.path), ""));
        let mut bench = Bench::with_the_cameras(cx, &server);

        let picture = bench.picture("bed");

        bench.until_it_is(&picture, Colour::Red);
        streamer.turns_blue();
        bench.until_it_is(&picture, Colour::Blue);

        assert_eq!(bench.size_of_the_picture(&picture), Some((64, 48)));

        bench.until("the dashboard's session is over", |_| {
            streamer.viewers() == 1
        });
        drop(picture);
        bench.click("console");
        bench.until("the streamer has no viewer left", |_| {
            streamer.viewers() == 0
        });
    }
}

#[gpui::test]
fn in_full_size_the_session_changes_hands_and_out_of_sight_none_is_left(cx: &mut TestAppContext) {
    let streamer = streamer();

    let server = Server::that_shows(&speaks(WHEP, &streamer.at(WHEP.path), ""));
    let mut bench = Bench::with_the_cameras(cx, &server);

    bench.until_it_is_seen("bed");
    bench.click("Full size, bed");
    bench.until("the session of the small picture is ended", |_| {
        streamer.viewers() == 1 && ended(&streamer) + 1 == begun(&streamer)
    });
    bench.click("Close");
    bench.until_it_is_seen("bed");
    bench
        .window
        .simulate_visibility_change(WindowVisibility::Hidden);
    bench.until("nobody watches behind other windows", |_| {
        streamer.viewers() == 0
    });

    assert_eq!(ended(&streamer), begun(&streamer));
}

#[gpui::test]
fn on_the_dashboard_one_session_is_held_and_it_ends_with_the_link(cx: &mut TestAppContext) {
    let streamer = streamer();
    let mut server = Server::that_shows(&speaks(WHEP, &streamer.at(WHEP.path), ""));

    let mut bench = Bench::live(cx, &server);

    bench.window.simulate_resize(size(px(1280.0), px(1600.0)));
    bench.until("the camera is on the dashboard", |bench| {
        bench.picture_on_the_dashboard().is_some()
    });

    let picture = bench.picture_on_the_dashboard().unwrap();

    bench.until("it is seen", |bench| bench.is_seen(&picture));

    assert_eq!(streamer.viewers(), 1);

    server.go_away();
    bench.until("the session ended with the link", |_| {
        streamer.viewers() == 0
    });
}

#[gpui::test]
fn what_does_not_come_gives_way_to_single_pictures_and_says_why(cx: &mut TestAppContext) {
    for (manner, says) in [
        (StreamerManner::IsOutOfReach, NO_WAY),
        (StreamerManner::Refuses, NOT_GIVEN),
        (
            StreamerManner::Babbles,
            "Shown as single pictures. Its streamer answered in a way that is not understood here.",
        ),
        (
            StreamerManner::KnowsAnotherVideoOnly,
            "Shown as single pictures. Its kind of video cannot be played here.",
        ),
    ] {
        let elsewhere = pictures_of(&[]);
        let stills = Server::that_shows(&elsewhere);
        let streamer = streamer();

        streamer.behaves(manner);

        let server = Server::that_shows(&speaks(WHEP, &streamer.at(WHEP.path), &still_of(&stills)));
        let mut bench = Bench::with_the_cameras(cx, &server);

        bench.until_within(NOTICED_WITHIN, "the reason is told", |bench| {
            bench.shows(says)
        });
        bench.until_it_is_seen("bed");

        assert_eq!(streamer.viewers(), 0);
    }
}

#[gpui::test]
fn without_single_pictures_it_is_tried_again(cx: &mut TestAppContext) {
    let streamer = streamer();

    streamer.behaves(StreamerManner::Refuses);

    let server = Server::that_shows(&speaks(WHEP, &streamer.at(WHEP.path), ""));
    let mut bench = Bench::with_the_cameras(cx, &server);

    let picture = bench.picture("bed");

    bench.until("it does not come", |bench| {
        bench
            .window
            .read(|cx| picture.read(cx).stand() == CameraStand::NotComing)
    });

    streamer.behaves(StreamerManner::Fine);
    bench.time_passes(LONGER_THAN_ANY_NAP);
    bench.until("it is seen after all", |bench| bench.is_seen(&picture));
}

#[gpui::test]
fn a_kind_of_video_nobody_here_plays_is_not_asked_for_again(cx: &mut TestAppContext) {
    let streamer = streamer();

    streamer.behaves(StreamerManner::KnowsAnotherVideoOnly);

    let server = Server::that_shows(&speaks(WHEP, &streamer.at(WHEP.path), ""));
    let mut bench = Bench::with_the_cameras(cx, &server);

    let picture = bench.picture("bed");

    bench.until("it is given up", |bench| {
        bench.says(&picture) == Onlooker::UNKNOWN_VIDEO
    });

    let heard = streamer.heard().len();

    bench.time_passes(LONGER_THAN_ANY_NAP);

    assert_eq!(streamer.heard().len(), heard);
}

#[gpui::test]
fn one_gone_in_the_middle_comes_back_by_itself(cx: &mut TestAppContext) {
    let streamer = streamer();

    let server = Server::that_shows(&speaks(WHEP, &streamer.at(WHEP.path), ""));
    let mut bench = Bench::with_the_cameras(cx, &server);

    let picture = bench.picture("bed");

    bench.until_it_is(&picture, Colour::Red);
    streamer.turns_blue();
    bench.until_it_is(&picture, Colour::Blue);

    streamer.hangs_up();
    bench.until("it is noticed", |bench| !bench.is_seen(&picture));
    bench.time_passes(LONGER_THAN_ANY_NAP);
    bench.until_it_is(&picture, Colour::Blue);
}

#[gpui::test]
fn behind_a_login_every_signal_brings_a_token_of_its_own(cx: &mut TestAppContext) {
    let streamer = streamer();
    let cameras = speaks(WHEP, &format!("{SIGNALS_BELOW}/bed"), "");

    cameras.passes_signals_on_to(streamer.address());

    let server = Server::that_shows(&cameras);

    server.force_logins();

    let mut bench = Bench::signed_in(cx, &server, Way::User);

    bench.click("cameras");
    bench.until("the cameras are read", |bench| bench.shows("card bed"));
    bench.until_it_is_seen("bed");
    bench.click("console");
    bench.until("every session is ended", |_| {
        begun(&streamer) > 0 && begun(&streamer) == ended(&streamer)
    });

    let lines = streamer.lines_heard();

    assert!(
        lines.iter().all(|line| line.contains("?token=")),
        "{lines:?}"
    );
    assert!(server.tokens_spent_on_pictures() >= lines.len());
    assert_eq!(server.pictures_refused(), 0);
}
