use leptos::prelude::*;
use tiller_client::{Session, SetupHint, Topic};

use crate::{
    link::{Feed, Outcome, Sent, expect_link},
    pane::Pane,
    parts::{
        button::{Button, Look},
        card::Card,
    },
    routes::{Route, Router},
};

#[component]
pub fn SetupHintCard() -> impl IntoView {
    let link = expect_link();
    let router = expect_context::<Router>();
    let pane = expect_context::<Pane>();

    let hint = link.follow(Feed::Topic(Topic::Setup), SetupHint::of);
    let refused = link.follow(Feed::Printer, |session: &Session| {
        session
            .refuses_to_put_the_setup_aside()
            .map(|reason| reason.to_string())
    });
    let sent = RwSignal::new(None::<Sent>);
    let outcome = link.outcome(sent.into());

    link.read_setup();

    Effect::new(move |_| {
        if outcome.get() == Outcome::Done {
            pane.take_the_focus();
        }
    });

    move || {
        hint.get().map(|hint| {
            view! {
                <Card title=hint.title>
                    <p>{hint.words}</p>
                    <div class="cluster">
                        <Button
                            label=SetupHint::LOOK
                            look=Look::Primary
                            on_press=move |()| router.go(&Route::path_to_the_setup())
                        />
                        <Button
                            label=SetupHint::PUT_ASIDE
                            look=Look::Bare
                            refused
                            is_busy=move || outcome.get() == Outcome::Waiting
                            on_press=move |()| sent.set(link.put_the_setup_aside())
                        />
                    </div>
                </Card>
            }
        })
    }
}
