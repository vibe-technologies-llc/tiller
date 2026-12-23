use leptos::{html, prelude::*};

use crate::{
    banner::Banner,
    browser::host,
    controls::{Confirmation, Controls},
    header::Header,
    link::{Feed, Link},
    navigation::Navigation,
    pages::{self, NoSuchPage},
    parts::{
        dialog::{LAYER_ID, OpenDialogs, PAGE_ID},
        toast::{ToastPile, Toasts},
    },
    routes::{Route, Router},
    stop_key::listen_for_the_stop_key,
};

#[component]
pub fn App() -> impl IntoView {
    let theme = RwSignal::new(tiller_theme::default_theme());
    let toasts = Toasts::default();
    let link = Link::start(toasts);
    let router = Router::start();
    let open_dialogs = OpenDialogs::default();

    listen_for_the_stop_key(link);
    provide_context(link);
    provide_context(router);
    provide_context(open_dialogs);
    provide_context(toasts);
    provide_context(Controls::new(link));

    let hostname = link.follow(Feed::Printer, |session| {
        session.hostname().map(str::to_owned)
    });
    let printer_name = Signal::derive(move || hostname.get().unwrap_or_else(host));
    let title = link.follow(Feed::Printer, move |session| {
        session.title(&printer_name.read())
    });

    Effect::new(move |_| document().set_title(&title.read()));

    let page = NodeRef::<html::Main>::new();

    Effect::new(move |_| {
        router.route();

        if let Some(page) = page.get_untracked() {
            page.set_scroll_top(0);
        }
    });

    view! {
        <div class="shell" style=move || theme.read().css_variables()>
            <Header printer_name />
            <div class="behind-dialogs" inert=move || open_dialogs.cover_the_page()>
                <Navigation />
                <main class="page" id=PAGE_ID tabindex="-1" node_ref=page>
                    <div class="page-inside">
                        <Banner printer_name />
                        {move || content(router.route())}
                    </div>
                </main>
            </div>
            <Confirmation />
            <div id=LAYER_ID></div>
            <ToastPile toasts />
        </div>
    }
}

fn content(route: Route) -> AnyView {
    match route {
        Route::Page(page) => pages::view(page).into_any(),
        #[cfg(debug_assertions)]
        Route::Parts => view! { <crate::showcase::Showcase /> }.into_any(),
        Route::Unknown => view! { <NoSuchPage /> }.into_any(),
    }
}
