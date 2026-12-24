use std::{
    ops::ControlFlow,
    thread,
    time::{Duration, Instant},
};

use async_channel::{Receiver, Sender, bounded, unbounded};
use rusty_h264_common::YuvFrame;
use tiller_protocol::Secret;

use super::*;
use crate::{Audience, Broadcast, LinkError, Piece, PretendStreamer, StreamerManner, Video};

const PATIENCE: Duration = Duration::from_secs(20);
const SHORT: Duration = Duration::from_millis(400);
const HERE: [u8; 4] = [127, 0, 0, 1];
const KINDS: [(Signalling, &str); 3] = [
    (Signalling::CameraStreamer, PretendStreamer::CAMERA_STREAMER),
    (Signalling::Go2Rtc, PretendStreamer::GO2RTC),
    (Signalling::Whep, "/bed/whep"),
];

type Known = fn(&LinkError) -> bool;

#[derive(Debug, PartialEq, Eq)]
enum Colour {
    Red,
    Blue,
    Another,
}

enum Seen {
    Picture(Colour),
    Over(LinkError),
}

struct Watcher {
    video: Video,
    tells: Sender<Seen>,
}

struct Watched {
    broadcast: Option<Broadcast>,
    seen: Receiver<Seen>,
}

impl Audience for Watcher {
    fn take(&mut self, piece: Piece) -> ControlFlow<()> {
        let Piece::Units(units) = piece else {
            panic!("a call gives units of video, not {piece:?}");
        };

        self.video.take_units(&units).unwrap();
        ControlFlow::Continue(())
    }

    fn is_up_to_date(&mut self) -> ControlFlow<()> {
        if let Some((frame, _)) = self.video.take_newest() {
            let _nobody_may_watch = self.tells.try_send(Seen::Picture(colour_of(&frame)));
        }

        ControlFlow::Continue(())
    }

    fn is_over(&mut self, why: LinkError) {
        let _nobody_may_watch = self.tells.try_send(Seen::Over(why));
    }
}

fn colour_of(frame: &YuvFrame) -> Colour {
    match (frame.u[0], frame.v[0]) {
        (98..=106, 236..) => Colour::Red,
        (236.., 114..=122) => Colour::Blue,
        _ => Colour::Another,
    }
}

impl Watched {
    fn next(&self) -> Seen {
        let begun = Instant::now();

        loop {
            if let Ok(seen) = self.seen.try_recv() {
                return seen;
            }

            assert!(begun.elapsed() < PATIENCE, "nothing was seen");

            thread::sleep(Duration::from_millis(5));
        }
    }

    fn until_it_is(&self, wanted: &Colour) {
        while !matches!(self.next(), Seen::Picture(colour) if colour == *wanted) {}
    }

    fn until_it_is_over(&self) -> LinkError {
        loop {
            if let Seen::Over(why) = self.next() {
                return why;
            }
        }
    }
}

fn call(streamer: &PretendStreamer, signalling: Signalling, path: &str) -> WebRtcCall {
    WebRtcCall::new(
        streamer.at("").parse().unwrap(),
        Vouching::default(),
        path.to_owned(),
        signalling,
    )
}

fn watch(call: WebRtcCall) -> Watched {
    let (tells, seen) = unbounded();
    let watcher = Watcher {
        video: Video::default(),
        tells,
    };

    Watched {
        broadcast: Some(Broadcast::call(call, watcher).unwrap()),
        seen,
    }
}

fn until(what: &str, mut is_so: impl FnMut() -> bool) {
    let begun = Instant::now();

    while !is_so() {
        assert!(begun.elapsed() < PATIENCE, "{what}");

        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_camera_of_each_kind_is_seen_in_its_colours_and_left_when_nobody_looks() {
    for (signalling, path) in KINDS {
        let streamer = PretendStreamer::start(HERE.into());
        let mut watched = watch(call(&streamer, signalling, path));

        watched.until_it_is(&Colour::Red);
        streamer.turns_blue();
        watched.until_it_is(&Colour::Blue);

        assert_eq!(streamer.viewers(), 1);

        watched.broadcast.take();
        until("the streamer is left", || streamer.viewers() == 0);

        if signalling == Signalling::Whep {
            until("the session is ended", || {
                streamer.lines_heard().last().unwrap() == "DELETE /bed/whep/session-1 HTTP/1.0"
            });
        }

        for heard in streamer.heard() {
            assert!(!heard.contains("sendrecv"), "{heard}");
            assert!(!heard.contains("m=audio"), "{heard}");
            assert!(!heard.contains("srflx"), "{heard}");
        }
    }
}

#[test]
fn each_way_a_streamer_fails_is_told_apart() {
    let failure = |signalling, path, manner| {
        let streamer = PretendStreamer::start(HERE.into());

        streamer.behaves(manner);

        let usual = call(&streamer, signalling, path);
        let short_only_for = |the_one, usual| if manner == the_one { SHORT } else { usual };

        let watched = watch(WebRtcCall {
            answers_within: short_only_for(StreamerManner::IsSilent, usual.answers_within),
            connects_within: short_only_for(StreamerManner::IsOutOfReach, usual.connects_within),
            shows_within: SHORT * 2,
            ..usual
        });

        watched.until_it_is_over()
    };
    let is_told: [(StreamerManner, Known); 6] = [
        (StreamerManner::Refuses, |why| {
            matches!(why, LinkError::NothingThere { .. })
        }),
        (StreamerManner::IsSilent, |why| {
            matches!(why, LinkError::TimedOut(_))
        }),
        (StreamerManner::Babbles, |why| {
            matches!(why, LinkError::SignalNotUnderstood { .. })
        }),
        (StreamerManner::IsOutOfReach, |why| {
            matches!(why, LinkError::NoWayThrough)
        }),
        (StreamerManner::SendsNoPicture, |why| {
            matches!(why, LinkError::Silent)
        }),
        (StreamerManner::KnowsAnotherVideoOnly, |why| {
            matches!(why, LinkError::NoKnownVideo(_))
        }),
    ];

    thread::scope(|scope| {
        for (signalling, path) in KINDS {
            for (manner, is_so) in is_told {
                scope.spawn(move || {
                    let why = failure(signalling, path, manner);

                    assert!(is_so(&why), "{signalling:?} {manner:?} {why:?}");
                });
            }
        }
    });
}

#[test]
fn a_streamer_that_goes_away_in_the_middle_is_noticed() {
    let streamer = PretendStreamer::start(HERE.into());
    let watched = watch(WebRtcCall {
        silence: SHORT,
        ..call(&streamer, Signalling::Go2Rtc, PretendStreamer::GO2RTC)
    });

    watched.until_it_is(&Colour::Red);
    streamer.goes_away();

    assert!(matches!(
        watched.until_it_is_over(),
        LinkError::Silent | LinkError::ServerLeft
    ));
}

#[test]
fn each_request_is_let_in_with_a_token_of_its_own() {
    let streamer = PretendStreamer::start(HERE.into());
    let (tokens, asked) = bounded::<Sender<Secret>>(1);

    thread::spawn(move || {
        for count in 1.. {
            let Ok(waits) = asked.recv_blocking() else {
                return;
            };

            waits.try_send(Secret::new(format!("once{count}"))).unwrap();
        }
    });

    let mut watched = watch(WebRtcCall {
        tokens: Some(tokens),
        ..call(&streamer, Signalling::Whep, "/bed/whep")
    });

    watched.until_it_is(&Colour::Red);
    watched.broadcast.take();
    until("the session is ended", || streamer.lines_heard().len() == 2);

    assert_eq!(
        streamer.lines_heard(),
        [
            "POST /bed/whep?token=once1 HTTP/1.0",
            "DELETE /bed/whep/session-1?token=once2 HTTP/1.0"
        ]
    );
}

#[test]
fn a_session_nobody_waited_for_is_ended_as_well() {
    for (signalling, path) in KINDS {
        let streamer = PretendStreamer::start(HERE.into());

        drop(watch(call(&streamer, signalling, path)));

        until("the session was begun", || streamer.sessions() == 1);
        until("the session is ended", || streamer.viewers() == 0);
    }
}

#[test]
fn a_session_without_a_video_known_here_is_ended_as_well() {
    let streamer = PretendStreamer::start(HERE.into());

    streamer.behaves(StreamerManner::KnowsAnotherVideoOnly);

    let watched = watch(call(&streamer, Signalling::Whep, "/bed/whep"));

    watched.until_it_is_over();

    assert_eq!(
        streamer.lines_heard().last().unwrap(),
        "DELETE /bed/whep/session-1 HTTP/1.0"
    );
}
