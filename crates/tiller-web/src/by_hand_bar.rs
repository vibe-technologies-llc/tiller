use leptos::prelude::*;
use tiller_client::{ByHand, Page, Topic};
use tiller_protocol::objects::MANUAL_PROBE;

use crate::{
    link::{Feed, expect_link},
    routes::Route,
};

#[component]
pub fn ByHandBar(#[prop(into)] route: Signal<Route>) -> impl IntoView {
    let link = expect_link();
    let from_probe = link.follow(Feed::Object(MANUAL_PROBE.to_owned()), ByHand::of);
    let from_printer = link.follow(Feed::Printer, ByHand::of);
    let from_mesh = link.follow(Feed::Topic(Topic::Mesh), ByHand::of);

    let shown = Memo::new(move |_| {
        from_probe.with(|_| ());
        from_printer.with(|_| ());
        from_mesh.with(|_| ());
        link.read(ByHand::of)
    });
    let is_shown = Memo::new(move |_| shown.read().is_active && shows_the_bar_on(&route.read()));
    let is_old = Memo::new(move |_| shown.read().is_old);
    let summary = Memo::new(move |_| shown.read().bar_summary());

    view! {
        <Show when=move || is_shown.get()>
            <div class="by-hand-bar" role="status" data-old=is_old>
                <span class="by-hand-bar-words number">{summary}</span>
                <a class="by-hand-bar-link" href=Route::path_to(Page::BedMesh)>
                    {ByHand::BAR_OPEN}
                </a>
            </div>
        </Show>
    }
}

fn shows_the_bar_on(route: &Route) -> bool {
    match route {
        Route::Page(Page::BedMesh) | Route::Printers => false,
        #[cfg(debug_assertions)]
        Route::Parts => false,
        _ => true,
    }
}
