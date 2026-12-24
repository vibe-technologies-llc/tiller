use leptos::prelude::*;
use tiller_client::{FilePath, ViewerBlank, ViewerOffer};

use crate::parts::{
    button::{Button, Look},
    empty::Empty,
    icon::Icon,
    progress::Progress,
};

#[component]
pub fn NothingOpen(
    #[prop(into)] blank: Signal<ViewerBlank>,
    #[prop(into)] on_load: Callback<FilePath>,
    #[prop(into)] on_call_off: Callback<()>,
) -> impl IntoView {
    let offer = Memo::new(move |_| blank.read().offer.clone());
    let is_reading = Memo::new(move |_| blank.read().transfer.is_some());
    let transfer = move |look: fn(&tiller_client::ShownTransfer) -> String| {
        Memo::new(move |_| blank.read().transfer.as_ref().map_or_default(look))
    };

    let words = transfer(|transfer| transfer.words.clone());
    let fraction = Memo::new(move |_| {
        blank
            .read()
            .transfer
            .as_ref()
            .and_then(|transfer| transfer.fraction)
            .unwrap_or_default()
    });

    view! {
        <Empty
            icon=Icon::Viewer
            title=move || blank.read().title.clone()
            words=move || blank.read().words.clone()
        >
            <Show when=move || is_reading.get()>
                <div class="viewer-reading">
                    <Progress label=ViewerBlank::READING fraction shown=words />
                    <p class="number quiet">{words}</p>
                    <Button
                        label=ViewerBlank::STOP_READING
                        icon=Icon::Close
                        on_press=move |()| on_call_off.run(())
                    />
                </div>
            </Show>
            {move || offer.get().map(|offer| view! { <Offered offer look=Look::Primary on_load /> })}
        </Empty>
    }
}

#[component]
pub fn Offered(
    offer: ViewerOffer,
    #[prop(into)] look: Signal<Look>,
    on_load: Callback<FilePath>,
) -> impl IntoView {
    let ViewerOffer {
        path,
        label,
        refused,
    } = offer;

    view! {
        <Button
            label
            look
            refused=Signal::stored(refused)
            on_press=move |()| on_load.run(path.clone())
        />
    }
}
