use std::time::Duration;

use leptos::{html, prelude::*};
use tiller_client::{CameraPlace, ShownCamera};

use super::{
    eyes::{Eyes, Seat},
    live::{Sight, Stand},
    nap::Nap,
};
use crate::{
    browser::{Screen, ScreenNews, since_the_epoch, socket_url},
    link::{Link, expect_link},
    parts::picture::{Request, Source},
};

const STILLS_WHILE_IT_WAITS: Duration = Duration::from_secs(1);
const MEASURED_EVERY: Duration = Duration::from_millis(500);
const LONGEST_FOR_A_STILL: Duration = Duration::from_secs(12);
const TROUBLE_MAY_BE_OLD_FOR: Duration = Duration::from_secs(4);

type Shown = Signal<Option<ShownCamera>>;

fn name_of(camera: Shown) -> Memo<String> {
    Memo::new(move |_| camera.with(|camera| camera.as_ref().map_or_default(ShownCamera::in_words)))
}

fn ask_for(request: Request, place: &CameraPlace) {
    #[allow(clippy::cast_possible_truncation)]
    let address = place.asked_anew(since_the_epoch().as_millis() as u64);

    if place.is_at_the_server() {
        request.make(Some(address));
    } else {
        request.make_elsewhere(address);
    }
}

fn last_address(source: Memo<Source>) -> Memo<Option<String>> {
    Memo::new(move |last: Option<&Option<String>>| match source.get() {
        Source::At { address, .. } => Some(address),
        Source::Nothing | Source::Refused { .. } => last.cloned().flatten(),
    })
}

fn is_refused(source: Memo<Source>) -> bool {
    matches!(*source.read(), Source::Refused { .. })
}

#[component]
pub fn Streamed(
    camera: Shown,
    stream: CameraPlace,
    still: Option<CameraPlace>,
    sight: Sight,
) -> impl IntoView {
    let seat = expect_context::<Eyes>().seat_at(&stream);
    let has_room = Memo::new(move |_| seat.may_stream());

    seat.wants_a_stream();

    move || {
        if has_room.get() {
            let place = stream.clone();

            return view! { <Stream camera place sight /> }.into_any();
        }

        if let Some(still) = still.clone() {
            view! { <Taken camera still every=STILLS_WHILE_IT_WAITS sight /> }.into_any()
        } else {
            sight.is(Stand::Waits);
            ().into_any()
        }
    }
}

#[component]
fn Stream(camera: Shown, place: CameraPlace, sight: Sight) -> impl IntoView {
    let link = expect_link();
    let is_old = link.is_old();
    let picture = NodeRef::<html::Img>::new();
    let held = StoredValue::new_local(None::<web_sys::HtmlImageElement>);
    let request = Request::new(link);
    let source = request.follow();
    let address = last_address(source);
    let nap = Nap::new();
    let place = StoredValue::new(place);

    let ask = move || place.with_value(|place| ask_for(request, place));
    let fail = move || {
        sight.is(Stand::NotComing);
        nap.try_again(ask);
    };

    Effect::new(move |_| {
        if !is_old.get() {
            ask();
        }
    });

    Effect::new(move |_| {
        if is_refused(source) {
            fail();
        }
    });

    Effect::new(move |_| held.set_value(picture.get()));

    let measuring = set_interval_with_handle(
        move || {
            if let Some(Some(picture)) = held.try_get_value() {
                let size = (picture.natural_width(), picture.natural_height());

                if size.0 > 0 {
                    nap.it_went_well();
                }

                sight.shows(size);
            }
        },
        MEASURED_EVERY,
    );

    on_cleanup(move || {
        if let Ok(measuring) = measuring {
            measuring.clear();
        }

        if let Some(Some(picture)) = held.try_get_value() {
            let _the_connection_ends_with_it = picture.remove_attribute("src");
        }
    });

    view! {
        <img node_ref=picture src=address alt=name_of(camera) on:error=move |_| fail() />
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Turn {
    Wanting,
    Asked,
    Resting,
}

#[derive(Clone, Copy)]
struct Taking {
    seat: Seat,
    request: Request,
    still: StoredValue<CameraPlace>,
    turn: RwSignal<Turn>,
}

impl Taking {
    fn new(link: Link, eyes: Eyes, still: CameraPlace) -> Self {
        Self {
            seat: eyes.seat_at(&still),
            request: Request::new(link),
            still: StoredValue::new(still),
            turn: RwSignal::new(Turn::Resting),
        }
    }

    fn want_the_next(self) {
        self.seat.wants_a_still();
        self.turn.set(Turn::Wanting);
    }

    fn ask_when_it_may(self) -> bool {
        let may_ask = self.turn.get() == Turn::Wanting && self.seat.may_ask_for_a_still();

        if may_ask {
            self.turn.set(Turn::Asked);
            self.still.with_value(|still| ask_for(self.request, still));
        }

        may_ask
    }

    fn is_done(self) -> bool {
        let was_asked = self.turn.get_untracked() == Turn::Asked;

        if was_asked {
            self.turn.set(Turn::Resting);
            self.seat.has_its_still();
        }

        was_asked
    }
}

#[component]
pub fn Taken(camera: Shown, still: CameraPlace, every: Duration, sight: Sight) -> impl IntoView {
    let taking = Taking::new(expect_link(), expect_context::<Eyes>(), still);
    let source = taking.request.follow();
    let address = last_address(source);
    let picture = NodeRef::<html::Img>::new();
    let nap = Nap::new();

    let next = move || taking.want_the_next();
    let fail = move || {
        if taking.is_done() {
            sight.is(Stand::NotComing);
            nap.try_again(next);
        }
    };
    let take = move |_| {
        if let Some(picture) = picture.get_untracked() {
            sight.shows((picture.natural_width(), picture.natural_height()));
        }

        if taking.is_done() {
            nap.it_went_well();
            nap.wake_after(every, next);
        }
    };

    Effect::new(move |_| {
        if taking.ask_when_it_may() {
            nap.wake_after(LONGEST_FOR_A_STILL, fail);
        }
    });

    Effect::new(move |_| {
        if is_refused(source) {
            fail();
        }
    });

    taking.want_the_next();

    view! {
        <img
            node_ref=picture
            src=address
            alt=name_of(camera)
            decoding="async"
            on:load=take
            on:error=move |_| fail()
        />
    }
}

#[component]
pub fn Played(camera: Shown, address: CameraPlace, sight: Sight) -> impl IntoView {
    let seat = expect_context::<Eyes>().seat_at(&address);
    let has_room = Memo::new(move |_| seat.may_stream());

    seat.wants_a_stream();

    move || {
        if !has_room.get() {
            sight.is(Stand::Waits);
            return ().into_any();
        }

        let screen = NodeRef::<html::Video>::new();
        let held = StoredValue::new_local(None::<web_sys::HtmlVideoElement>);

        Effect::new(move |_| held.set_value(screen.get()));

        on_cleanup(move || {
            if let Some(Some(screen)) = held.try_get_value() {
                let _the_connection_ends_with_it = screen.remove_attribute("src");

                screen.load();
            }
        });

        view! {
            <video
                node_ref=screen
                src=address.address().to_owned()
                aria-label=name_of(camera)
                autoplay
                muted
                prop:muted=true
                playsinline
                on:loadeddata=move |_| measure(screen, sight)
                on:error=move |_| sight.is(Stand::Unplayable)
            ></video>
        }
        .into_any()
    }
}

#[component]
pub fn Video(camera: Shown, path: String, sight: Sight) -> impl IntoView {
    let eyes = expect_context::<Eyes>();
    let screen = NodeRef::<html::Video>::new();
    let playing = StoredValue::new_local(None::<Screen>);
    let request = Request::new(expect_link());
    let source = request.follow();
    let nap = Nap::new();
    let settling = Nap::new();
    let has_settled = RwSignal::new(false);
    let path = StoredValue::new(CameraPlace::AtTheServer(path));

    let trouble = Memo::new(move |_| {
        camera.with(|camera| {
            let camera = camera.as_ref()?;

            camera
                .is_without_video
                .then(|| camera.trouble.clone())
                .flatten()
        })
    });
    let give_up = move |trouble: Option<String>| {
        if let Some(Some(uid)) =
            camera.try_with_untracked(|camera| Some(camera.as_ref()?.uid.clone()))
        {
            eyes.give_up_the_video_of(&uid, trouble);
        }
    };

    let ask = move || path.with_value(|path| ask_for(request, path));
    let fail = move || {
        sight.is(Stand::NotComing);
        nap.try_again(ask);
    };
    let hear = move |news| match news {
        ScreenNews::CannotPlay => eyes.play_no_video(),
        ScreenNews::NeverMoved => give_up(None),
        ScreenNews::Ended => fail(),
    };

    ask();
    settling.wake_after(TROUBLE_MAY_BE_OLD_FOR, move || has_settled.set(true));

    Effect::new(move |_| {
        let Some(screen) = screen.get() else {
            return;
        };

        match source.get() {
            Source::At { address, .. } => {
                playing.set_value(None);
                playing.set_value(Screen::open(screen, &socket_url(&address), hear));
            }

            Source::Refused { .. } => fail(),
            Source::Nothing => {}
        }
    });

    Effect::new(move |was_without: Option<bool>| {
        let trouble = trouble.get();
        let is_without = trouble.is_some();
        let is_new = has_settled.get() || was_without == Some(false);

        if is_without && is_new && !sight.is_seen() {
            give_up(trouble);
        }

        is_without
    });

    view! {
        <video
            node_ref=screen
            aria-label=name_of(camera)
            autoplay
            muted
            prop:muted=true
            playsinline
            on:loadeddata=move |_| {
                nap.it_went_well();
                measure(screen, sight);
            }
            on:resize=move |_| measure(screen, sight)
        ></video>
    }
}

fn measure(screen: NodeRef<html::Video>, sight: Sight) {
    if let Some(screen) = screen.get_untracked() {
        sight.shows((screen.video_width(), screen.video_height()));
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use tiller_client::Onlooker;

    use super::*;
    use crate::bench::Bench;

    fn still(name: &str) -> CameraPlace {
        CameraPlace::AtTheServer(format!("/{name}?action=snapshot"))
    }

    #[test]
    fn stills_of_several_cameras_are_asked_for_one_after_another() {
        let bench = Bench::with(json!({}));
        let eyes = Eyes::of(Onlooker::default(), Signal::stored(true));

        let [front, back] =
            ["front", "back"].map(|name| Taking::new(bench.link, eyes, still(name)));
        let source = back.request.follow();

        front.want_the_next();
        back.want_the_next();

        assert!(front.ask_when_it_may());
        assert!(!front.ask_when_it_may());
        assert!(!back.ask_when_it_may());
        assert!(!back.is_done());
        assert_eq!(last_address(source).get_untracked(), None);

        assert!(front.is_done());

        front.want_the_next();

        assert!(back.ask_when_it_may());
        assert!(!front.ask_when_it_may());
        assert!(
            last_address(source)
                .get_untracked()
                .unwrap()
                .starts_with("/back?action=snapshot&at=")
        );
    }

    #[test]
    fn a_still_that_is_no_longer_wanted_gives_its_turn_away() {
        let bench = Bench::with(json!({}));
        let eyes = Eyes::of(Onlooker::default(), Signal::stored(true));
        let owner = Owner::new();

        let gone = owner.with(|| Taking::new(bench.link, eyes, still("front")));
        let stays = Taking::new(bench.link, eyes, still("back"));

        gone.want_the_next();
        stays.want_the_next();

        assert!(gone.ask_when_it_may());
        assert!(!stays.ask_when_it_may());

        owner.cleanup();

        assert!(stays.ask_when_it_may());
    }
}
