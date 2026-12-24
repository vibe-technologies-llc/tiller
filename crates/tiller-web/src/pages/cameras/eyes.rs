use std::sync::atomic::{AtomicU64, Ordering};

use leptos::prelude::*;
use tiller_client::{Berth, Berths, CameraPlace, Onlooker, ShownCamera, Topic};

use crate::{
    browser::{follow_the_tab, hostname, is_protected, plays_playlists, plays_video, plays_webrtc},
    link::{Feed, Link},
};

static LAST_HOLDER: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy)]
pub struct Eyes {
    onlooker: RwSignal<Onlooker>,
    berths: RwSignal<Berths>,
    in_full: RwSignal<Option<String>>,
    is_tab_seen: Signal<bool>,
}

#[derive(Clone, Copy)]
pub struct Seat {
    eyes: Eyes,
    berth: StoredValue<Berth>,
}

impl Eyes {
    pub fn open(link: Link) -> Self {
        let onlooker = Onlooker {
            host: hostname(),
            is_protected: is_protected(),
            plays_video: plays_video(),
            plays_playlists: plays_playlists(),
            plays_addresses: true,
            plays_webrtc: plays_webrtc(),
            ..Onlooker::default()
        };

        let eyes = Self::of(onlooker, follow_the_tab().into());

        eyes.look_afresh_whenever_it_is_back(link);
        eyes
    }

    fn look_afresh_whenever_it_is_back(self, link: Link) {
        let is_old = link.is_old();

        Effect::new(move |was_old: Option<bool>| {
            let is_old = is_old.get();

            if was_old == Some(true) && !is_old {
                self.try_every_video_again();
            }

            is_old
        });
    }

    pub fn of(onlooker: Onlooker, is_tab_seen: Signal<bool>) -> Self {
        Self {
            onlooker: RwSignal::new(onlooker),
            berths: RwSignal::new(Berths::default()),
            in_full: RwSignal::new(None),
            is_tab_seen,
        }
    }

    pub fn follow_all(self, link: Link) -> Memo<Vec<ShownCamera>> {
        link.follow(Feed::Topic(Topic::Cameras), move |session| {
            ShownCamera::all(session, &self.onlooker.read())
        })
    }

    pub fn follow_the_first(self, link: Link) -> Memo<Option<ShownCamera>> {
        link.follow(Feed::Topic(Topic::Cameras), move |session| {
            ShownCamera::first(session, &self.onlooker.read())
        })
    }

    pub fn follow(self, uid: String, link: Link) -> Memo<Option<ShownCamera>> {
        link.follow(Feed::Topic(Topic::Cameras), move |session| {
            ShownCamera::called(session, &uid, &self.onlooker.read())
        })
    }

    pub fn may_look(self, is_in_full: bool) -> bool {
        self.is_tab_seen.get() && (is_in_full || self.in_full.read().is_none())
    }

    pub fn play_no_video(self) {
        self.onlooker
            .update(|onlooker| onlooker.plays_video = false);
    }

    pub fn give_up_the_video_of(self, uid: &str, trouble: Option<String>) {
        self.onlooker
            .update(|onlooker| onlooker.give_up_the_video_of(uid, trouble));
    }

    pub fn try_the_video_again(self, uid: &str) {
        self.onlooker
            .update(|onlooker| onlooker.try_the_video_again(uid));
    }

    pub fn try_every_video_again(self) {
        self.onlooker.update(Onlooker::try_every_video_again);
    }

    pub fn show_in_full(self, uid: &str) {
        self.in_full.set(Some(uid.to_owned()));
    }

    pub fn show_none_in_full(self) {
        self.in_full.set(None);
    }

    pub fn in_full(self) -> Signal<Option<String>> {
        self.in_full.into()
    }

    pub fn seat_at(self, place: &CameraPlace) -> Seat {
        let holder = LAST_HOLDER.fetch_add(1, Ordering::Relaxed);
        let seat = Seat {
            eyes: self,
            berth: StoredValue::new(Berth {
                host: place.host().to_owned(),
                holder,
            }),
        };

        on_cleanup(move || {
            let _the_app_may_be_gone = self.berths.try_update(|berths| berths.leave(holder));
        });

        seat
    }
}

impl Seat {
    pub fn wants_a_stream(self) {
        self.eyes
            .berths
            .update(|berths| berths.wants_a_stream(self.berth.get_value()));
    }

    pub fn may_stream(self) -> bool {
        self.eyes.berths.read().may_stream(&self.berth.get_value())
    }

    pub fn wants_a_still(self) {
        self.eyes
            .berths
            .update(|berths| berths.wants_a_still(self.berth.get_value()));
    }

    pub fn may_ask_for_a_still(self) -> bool {
        self.eyes
            .berths
            .read()
            .may_ask_for_a_still(&self.berth.get_value())
    }

    pub fn has_its_still(self) {
        self.eyes
            .berths
            .update(|berths| berths.has_its_still(self.berth.read_value().holder));
    }
}
