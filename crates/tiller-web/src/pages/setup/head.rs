use leptos::prelude::*;
use tiller_client::{Action, SetupHead, Tone};

use super::follow_the_setup;
use crate::{
    controls::ActionButton,
    link::expect_link,
    parts::{button::Look, icon::Icon, toned},
};

#[component]
pub fn Head() -> impl IntoView {
    let head = follow_the_setup(expect_link(), SetupHead::of);

    let headline =
        Memo::new(move |_| head.with(|head| head.as_ref().map_or("", |head| head.headline)));
    let words = Memo::new(move |_| {
        head.with(|head| head.as_ref().map_or_default(|head| head.words.clone()))
    });
    let tone = Memo::new(move |_| {
        toned(head.with(|head| head.as_ref().map_or(Tone::Quiet, |head| head.tone)))
    });
    let offers_a_restart = Memo::new(move |_| {
        head.with(|head| head.as_ref().is_some_and(|head| head.offers_a_restart))
    });

    view! {
        <section class="card" aria-label=SetupHead::STATE>
            <div class="card-body">
                <div class="says" role="status">
                    <p class="says-headline state" data-tone=tone>
                        {headline}
                    </p>
                    <p>{words}</p>
                </div>
                <Show when=move || offers_a_restart.get()>
                    <div class="cluster">
                        <ActionButton
                            action=Action::RestartKlipper
                            look=Look::Primary
                            icon=Icon::Restart
                        />
                    </div>
                </Show>
            </div>
        </section>
    }
}
