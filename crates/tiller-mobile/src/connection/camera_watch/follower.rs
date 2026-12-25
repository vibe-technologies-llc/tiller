use std::{
    hash::{BuildHasher as _, RandomState},
    sync::Arc,
    time::{Duration, Instant},
};

use tiller_client::{
    Backoff, CameraFeed, CameraPlace, CameraStand, LARGEST_PICTURE, Onlooker, Phase, ShownCamera,
    Ticket, VideoHope, with_token,
};
use tiller_link::{Address, Broadcast, BroadcastKind, Followed, Standing};
use tiller_protocol::{Secret, calls::access::GetOneShotToken};

use super::{
    developing::Developing,
    slot::{Ending, Slot},
};
use crate::{ShownCameraWatch, connection::core::Core};

const LARGEST_PIECE_OF_VIDEO: usize = 16 * 1024 * 1024;
const SILENCE: Duration = Duration::from_secs(10);
const TRIES_A_TOKEN_AGAIN_AFTER: Duration = Duration::from_secs(1);

#[derive(Clone, PartialEq, Eq)]
struct Source {
    kind: BroadcastKind,
    place: CameraPlace,
}

struct Running {
    source: Source,
    began: Instant,
    _broadcast: Broadcast,
}

struct Sight {
    is_connected: bool,
    needs_a_token: bool,
    camera: Option<ShownCamera>,
}

pub struct Follower {
    core: Arc<Core>,
    uid: String,
    slot: Arc<Slot>,
    onlooker: Onlooker,
    hope: VideoHope,
    backoff: Backoff,
    running: Option<Running>,
    retry_at: Option<Instant>,
    token: Option<Ticket<Secret>>,
    stand: CameraStand,
    have_pictures_failed: bool,
    beginnings: u64,
}

impl Follower {
    pub fn new(core: Arc<Core>, uid: String, slot: Arc<Slot>) -> Self {
        let onlooker = Onlooker {
            plays_video: true,
            ..core.onlooker()
        };

        let beginnings = slot.beginnings();

        Self {
            core,
            uid,
            slot,
            onlooker,
            hope: VideoHope::default(),
            backoff: Backoff::for_a_picture(),
            running: None,
            retry_at: None,
            token: None,
            stand: CameraStand::Coming,
            have_pictures_failed: false,
            beginnings,
        }
    }

    pub fn follow(mut self) {
        while self.slot.stays_wanted() {
            let until = self.step();

            self.slot.wait(until);
        }
    }

    fn step(&mut self) -> Option<Instant> {
        let beginnings = self.slot.beginnings();

        if self.beginnings != beginnings {
            self.beginnings = beginnings;
            self.start_over();
            self.onlooker.try_every_video_again();
        }

        let sight = self.look();

        if !sight.is_connected {
            self.start_over();
            self.onlooker.try_every_video_again();
            self.tell(None);
            return None;
        }

        let Some(camera) = sight.camera else {
            self.start_over();
            self.tell(None);
            return None;
        };

        if self.hear_of_the_ending() || self.judge_the_video(&camera) {
            return Some(Instant::now());
        }

        let source = source_of(&camera);

        if self
            .running
            .as_ref()
            .is_some_and(|running| Some(&running.source) != source.as_ref())
        {
            self.start_over();
        }

        if let Some(source) = source {
            self.begin(source, sight.needs_a_token);
        }

        self.tell(Some(&camera));
        self.next_look()
    }

    fn look(&self) -> Sight {
        self.core.look(|view| Sight {
            is_connected: matches!(view.standing, Standing::Connected(_))
                && view.session.phase() == Phase::Live,
            needs_a_token: view.session.needs_a_token(),
            camera: ShownCamera::called(view.session, &self.uid, &self.onlooker),
        })
    }

    fn start_over(&mut self) {
        self.stop_the_stream();
        self.hope = VideoHope::default();
        self.backoff = Backoff::for_a_picture();
        self.retry_at = None;
        self.token = None;
        self.stand = CameraStand::Coming;
        self.have_pictures_failed = false;
    }

    fn stop_the_stream(&mut self) {
        if self.running.take().is_some() {
            self.slot.take_down();
        }
    }

    fn hear_of_the_ending(&mut self) -> bool {
        let Some(ending) = self.slot.take_the_ending() else {
            return false;
        };
        let Some(kind) = self.running.as_ref().map(|running| running.source.kind) else {
            return false;
        };
        let is_seen = self.slot.has_seen();

        self.stop_the_stream();

        match (kind, ending) {
            (BroadcastKind::Video, Ending::UnknownVideo) => {
                self.give_up_the_video(Some(Onlooker::UNKNOWN_VIDEO.to_owned()));
            }

            (BroadcastKind::Video, Ending::Silent) if !is_seen => self.give_up_the_video(None),

            _ => {
                self.have_pictures_failed |= kind == BroadcastKind::Pictures && !is_seen;
                self.try_again_later();
            }
        }

        true
    }

    fn judge_the_video(&mut self, camera: &ShownCamera) -> bool {
        let Some(running) = self
            .running
            .as_ref()
            .filter(|running| running.source.kind == BroadcastKind::Video)
        else {
            return false;
        };
        let watched = running.began.elapsed();
        let is_seen = self.slot.has_seen();

        if watched >= VideoHope::TROUBLE_MAY_BE_OLD_FOR {
            self.hope.settle();
        }

        let trouble = camera.trouble_of_its_video().map(str::to_owned);

        if self.hope.is_lost(trouble.is_some(), is_seen) {
            self.stop_the_stream();
            self.give_up_the_video(trouble);
            return true;
        }

        if !is_seen && watched >= VideoHope::MOVES_WITHIN {
            self.stop_the_stream();
            self.give_up_the_video(None);
            return true;
        }

        false
    }

    fn give_up_the_video(&mut self, trouble: Option<String>) {
        self.onlooker.give_up_the_video_of(&self.uid, trouble);
        self.start_over();
    }

    fn try_again_later(&mut self) {
        self.stand = CameraStand::NotComing;
        self.retry_at = Some(Instant::now() + self.backoff.wait(roll()));
    }

    fn begin(&mut self, source: Source, needs_a_token: bool) {
        let is_too_early = self.retry_at.is_some_and(|moment| Instant::now() < moment);

        if self.running.is_some() || is_too_early {
            return;
        }

        let Some((address, path)) = self.way_to(&source.place, needs_a_token) else {
            return;
        };
        let generation = self.slot.take_down();

        let followed = Followed {
            address,
            vouching: self.core.vouching(),
            path,
            pass: None,
            kind: source.kind,
            largest: match source.kind {
                BroadcastKind::Pictures => LARGEST_PICTURE,
                BroadcastKind::Video => LARGEST_PIECE_OF_VIDEO,
            },
            first_within: VideoHope::MOVES_WITHIN,
            silence: SILENCE,
        };
        let audience = Developing::new(Arc::clone(&self.slot), generation);

        match Broadcast::follow(followed, audience) {
            Ok(broadcast) => {
                self.retry_at = None;
                self.stand = CameraStand::Coming;
                self.running = Some(Running {
                    source,
                    began: Instant::now(),
                    _broadcast: broadcast,
                });
            }

            Err(_) => self.try_again_later(),
        }
    }

    fn way_to(&mut self, place: &CameraPlace, needs_a_token: bool) -> Option<(Address, String)> {
        match place {
            CameraPlace::Elsewhere(url) => {
                let way = Address::of_a_camera(url).ok();

                if way.is_none() {
                    self.try_again_later();
                }

                way
            }

            CameraPlace::AtTheServer(path) if !needs_a_token => {
                Some((self.core.address.clone(), path.clone()))
            }

            CameraPlace::AtTheServer(path) => self
                .token_for_the_next_stream()
                .map(|token| (self.core.address.clone(), with_token(path, &token))),
        }
    }

    fn token_for_the_next_stream(&mut self) -> Option<Secret> {
        let Some(asked) = &self.token else {
            self.token = self.core.ask(&GetOneShotToken {});

            if self.token.is_none() {
                self.retry_at = Some(Instant::now() + TRIES_A_TOKEN_AGAIN_AFTER);
            }

            return None;
        };

        let token = asked.outcome()?.as_ref().ok().cloned();

        self.token = None;

        if token.is_none() {
            self.try_again_later();
        }

        token
    }

    fn tell(&self, camera: Option<&ShownCamera>) {
        let shows_picture = self.slot.has_seen();
        let stand = if shows_picture {
            CameraStand::Seen
        } else {
            self.stand
        };

        self.slot.show_state(ShownCameraWatch {
            words: camera.map_or_else(String::new, |camera| camera.says(stand, true).to_owned()),
            trouble: camera.and_then(|camera| camera.trouble.clone()),
            takes_stills: camera.is_some_and(|camera| match camera.feed {
                CameraFeed::Stills { .. } => true,
                CameraFeed::Pictures { .. } => self.have_pictures_failed && !shows_picture,
                _ => false,
            }),
            shows_picture,
        });
    }

    fn next_look(&self) -> Option<Instant> {
        let watched = self
            .running
            .as_ref()
            .filter(|running| running.source.kind == BroadcastKind::Video)
            .filter(|_| !self.slot.has_seen())
            .map(|running| {
                let settles = running.began + VideoHope::TROUBLE_MAY_BE_OLD_FOR;

                if Instant::now() < settles {
                    settles
                } else {
                    running.began + VideoHope::MOVES_WITHIN
                }
            });

        watched.into_iter().chain(self.retry_at).min()
    }
}

fn source_of(camera: &ShownCamera) -> Option<Source> {
    match &camera.feed {
        CameraFeed::Video { path } => Some(Source {
            kind: BroadcastKind::Video,
            place: CameraPlace::AtTheServer(path.clone()),
        }),

        CameraFeed::Pictures { stream, .. } => Some(Source {
            kind: BroadcastKind::Pictures,
            place: stream.clone(),
        }),

        CameraFeed::Stills { .. }
        | CameraFeed::Played { .. }
        | CameraFeed::WebRtc { .. }
        | CameraFeed::Unseen { .. } => None,
    }
}

fn roll() -> u32 {
    let [.., a, b, c, d] = RandomState::new().hash_one(()).to_ne_bytes();

    u32::from_ne_bytes([a, b, c, d])
}
