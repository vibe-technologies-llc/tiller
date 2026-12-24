use leptos::prelude::*;
use tiller_client::SigningIn;

use crate::{
    browser::host,
    link::{Feed, Standing, expect_link},
    parts::{
        button::{Button, Look},
        card::Card,
        dialog::Dialog,
    },
};

#[component]
pub fn AccountCard() -> impl IntoView {
    let link = expect_link();
    let standing = link.standing();
    let is_asked = RwSignal::new(false);

    let who = link.follow(Feed::Printer, |session| {
        session
            .credential()
            .map(|_| session.signed_in_as().map(str::to_owned))
    });
    let is_signed_in = Memo::new(move |_| who.read().is_some());
    let hostname = link.follow(Feed::Printer, |session| {
        session.hostname().map(str::to_owned)
    });

    let words = move || {
        who.with(|who| {
            who.as_ref().map_or_default(|name| {
                name.as_deref().map_or_else(
                    || SigningIn::WITH_THE_API_KEY.to_owned(),
                    SigningIn::as_user,
                )
            })
        })
    };
    let refused = Signal::derive(move || {
        (standing.get() != Standing::Connected).then(|| SigningIn::NOT_CONNECTED.to_owned())
    });
    let title = Signal::derive(move || SigningIn::out_of(&hostname.get().unwrap_or_else(host)));

    view! {
        <Show when=move || is_signed_in.get()>
            <Card title=SigningIn::THE_CARD>
                <p>{words}</p>
                <Button label=SigningIn::SIGN_OUT refused on_press=move |()| is_asked.set(true) />
            </Card>
        </Show>
        <Show when=move || is_asked.get() && is_signed_in.get()>
            <Dialog title on_close=move |()| is_asked.set(false)>
                <p>
                    {move || {
                        who.with(|who| {
                            SigningIn::what_signing_out_does(
                                who.as_ref().and_then(|name| name.as_deref()),
                            )
                        })
                    }}
                </p>
                <div class="dialog-buttons">
                    <Button
                        label=SigningIn::STAY_SIGNED_IN
                        is_first=true
                        on_press=move |()| is_asked.set(false)
                    />
                    <Button
                        label=SigningIn::SIGN_OUT
                        look=Look::Danger
                        on_press=move |()| {
                            is_asked.set(false);
                            link.sign_out();
                        }
                    />
                </div>
            </Dialog>
        </Show>
    }
}
