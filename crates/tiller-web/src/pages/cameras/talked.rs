use leptos::{html, prelude::*};
use tiller_client::{CameraPlace, CameraStand, Session, WebRtcHope, WebRtcNext, WebRtcTrouble};
use tiller_protocol::calls::webcams::Signalling;

use super::{
    eyes::Eyes,
    feeds::{Shown, measure, name_of},
    live::Sight,
    nap::Nap,
};
use crate::{
    browser::{Called, WebRtcCall},
    link::{Link, expect_link},
};

fn called(link: Link, signalling: Signalling, place: &CameraPlace) -> Called {
    let needs_tokens = place.is_at_the_server() && link.read(Session::needs_a_token);

    Called {
        signalling,
        address: place.address().to_owned(),
        tokens: needs_tokens.then(|| Box::new(move || link.ask_for_a_token()) as _),
    }
}

#[component]
pub fn Talked(
    camera: Shown,
    signalling: Signalling,
    address: CameraPlace,
    sight: Sight,
) -> impl IntoView {
    let link = expect_link();
    let eyes = expect_context::<Eyes>();
    let is_old = link.is_old();
    let screen = NodeRef::<html::Video>::new();
    let call = StoredValue::new_local(None::<WebRtcCall>);
    let hope = StoredValue::new(WebRtcHope::default());
    let nap = Nap::new();
    let place = StoredValue::new(address);
    let again = Trigger::new();

    let fail = move |trouble: WebRtcTrouble| {
        let known = camera.try_with_untracked(|camera| {
            let camera = camera.as_ref()?;

            Some((camera.uid.clone(), camera.snapshot.is_some()))
        });
        let Some(Some((uid, has_next_best))) = known else {
            return;
        };

        let next = hope.try_update_value(|hope| {
            if sight.is_seen_now() {
                hope.is_seen();
            }

            hope.after(trouble, has_next_best)
        });

        match next {
            Some(WebRtcNext::TryAgainIn(pause)) => {
                sight.is(CameraStand::NotComing);
                nap.wake_after(pause, move || again.notify());
            }

            Some(WebRtcNext::GiveUp) => eyes.give_up_the_video_of(&uid, Some(trouble.to_string())),
            None => {}
        }
    };

    Effect::new(move |_| {
        again.track();

        let screen = screen.get();

        call.set_value(None);

        if is_old.get() {
            sight.is(CameraStand::Coming);
            return;
        }

        if let Some(screen) = screen {
            let called = place.with_value(|place| called(link, signalling, place));

            let begun = WebRtcCall::begin(called, screen, fail);

            if begun.is_none() {
                fail(WebRtcTrouble::UnknownVideo);
            }

            call.set_value(begun);
        }
    });

    on_cleanup(move || {
        let _the_session_ends_with_it = call.try_set_value(None);
    });

    view! {
        <video
            node_ref=screen
            aria-label=name_of(camera)
            autoplay
            muted
            prop:muted=true
            playsinline
            on:loadeddata=move |_| measure(screen, sight)
            on:resize=move |_| measure(screen, sight)
        ></video>
    }
}
