use leptos::prelude::*;
use tiller_client::{FilePath, Page, Subject};

use crate::{
    appearance::Appearance,
    banner::Banner,
    browser::{Uncovered, follow_the_uncovered, host},
    by_hand_bar::ByHandBar,
    controls::{Confirmation, Controls},
    header::Header,
    in_hand::{Carrying, InHand},
    link::{Feed, Link},
    navigation::Navigation,
    overview::Printers,
    pages::{
        self, CameraPage, Desk, EditorDesk, EditorPage, Eyes, FilePage, FilesView, HistoryView,
        NoSuchPage, PrintPage, SendingPanel, SetupPage, SignInPage, UploadDesk, ViewerDesk,
    },
    pane::Pane,
    parts::{
        dialog::{LAYER_ID, OpenDialogs, PAGE_ID},
        toast::{ToastPile, Toasts},
    },
    print_bar::PrintBar,
    routes::{Route, Router},
    stop_key::listen_for_the_stop_key,
    switcher::{QuickSwitcher, SwitcherDesk},
    wash::PrintColour,
};

#[component]
pub fn App() -> impl IntoView {
    let toasts = Toasts::default();
    let link = Link::start(toasts);
    let appearance = Appearance::start(link);
    let router = Router::start();
    let open_dialogs = OpenDialogs::default();
    let pane = Pane::new();
    let uncovered = follow_the_uncovered();
    let viewer = ViewerDesk::new(link).goes_on_by_itself();

    let editor = EditorDesk::new(link).goes_on_by_itself(router);

    listen_for_the_stop_key(link);
    provide_context(link);
    provide_context(appearance);
    provide_context(router);
    provide_context(open_dialogs);
    provide_context(toasts);
    provide_context(pane);
    provide_context(HistoryView::new());
    provide_context(UploadDesk::new(link).goes_on_by_itself());
    provide_context(viewer);
    provide_context(editor);

    let files_view = files_view_over(viewer, router);
    let in_hand = InHand::new(link);

    provide_context(files_view);
    provide_context(in_hand);
    provide_context(Eyes::open(link));

    let controls = Controls::new(link);

    provide_context(controls);
    provide_context(Desk::default());

    let colour = PrintColour::new();

    provide_context(colour);

    let hostname = link.follow(Feed::Printer, |session| {
        session.hostname().map(str::to_owned)
    });
    let printer_name = Signal::derive(move || hostname.get().unwrap_or_else(host));

    let_one_switch(link, router, printer_name, open_dialogs);

    let title = link.follow(Feed::Printer, move |session| {
        session.title(&printer_name.read())
    });

    Effect::new(move |_| document().set_title(&title.read()));

    Effect::new(move |_| {
        if router.route() == Route::Printers {
            controls.leave_printer();
        }

        pane.scroll_to(0);
    });

    let shown = shown_route(router);

    let asks_for_a_login = link.asks_for_a_login();
    let show_login = Memo::new(move |_| asks_for_a_login.get() && shown.get() != Route::Printers);
    let shows_the_page =
        Memo::new(move |_| !show_login.get() || editor.read(|editor| editor.leaving().is_some()));
    let route = Signal::derive(move || router.route());
    let shows_a_printer = Memo::new(move |_| shown.get() != Route::Printers && !show_login.get());

    let_arrivals_in(router, files_view, in_hand, shows_a_printer);

    let wash = colour.follow(link, appearance, route);

    view! {
        <div
            class="shell"
            style=move || {
                appearance.css() + &wash.get() + &uncovered.get().map_or_default(Uncovered::css)
            }
            data-low=move || uncovered.get().is_some_and(Uncovered::is_low)
        >
            <Header printer_name />
            <div class="behind-dialogs" inert=move || open_dialogs.cover_the_page()>
                <Navigation />
                <main
                    class="page"
                    id=PAGE_ID
                    tabindex="-1"
                    node_ref=pane.node
                    on:scroll=move |_| pane.was_scrolled()
                >
                    <div class="page-inside" data-login=move || show_login.get()>
                        <Show when=move || shown.get() != Route::Printers>
                            <Banner printer_name />
                        </Show>
                        {move || shows_a_printer.get().then(|| view! { <ByHandBar route /> })}
                        <Show when=move || show_login.get()>
                            <SignInPage printer_name />
                        </Show>
                        {move || shows_the_page.get().then(|| content(shown.get()))}
                        <Show when=move || shows_a_printer.get()>
                            <SendingPanel />
                        </Show>
                    </div>
                </main>
                <Show when=move || !show_login.get()>
                    <PrintBar route />
                </Show>
            </div>
            <Confirmation />
            <QuickSwitcher />
            <Carrying />
            <div id=LAYER_ID></div>
            <ToastPile toasts />
        </div>
    }
}

fn shown_route(router: Router) -> Memo<Route> {
    Memo::new(move |_| match router.route() {
        Route::Folder(_) => Route::Page(Page::Files),
        Route::View(_) => Route::Page(Page::Viewer),
        route => route,
    })
}

fn let_one_switch(
    link: Link,
    router: Router,
    printer_name: Signal<String>,
    open_dialogs: OpenDialogs,
) {
    let printers = Printers::new(printer_name);
    let switcher = SwitcherDesk::new(link, router, printers, open_dialogs);

    switcher.listen_for_its_key();
    provide_context(printers);
    provide_context(switcher);
}

fn files_view_over(viewer: ViewerDesk, router: Router) -> FilesView {
    FilesView::new(
        Callback::new(move |path: FilePath| viewer.view(&path, router)),
        Callback::new(move |path: FilePath| {
            let address = Subject::of_a_file(&path)
                .as_ref()
                .and_then(Route::path_to_edit);

            if let Some(address) = address {
                router.go(&address);
            }
        }),
    )
}

fn let_arrivals_in(router: Router, view: FilesView, in_hand: InHand, shows_a_printer: Memo<bool>) {
    Effect::new(move |_| {
        view.follow_the_route(&router.route());

        let takes = shows_a_printer.get();

        in_hand.takes_arrivals_into(takes.then(|| view.folder_last_open()));
    });
}

fn content(route: Route) -> AnyView {
    match route {
        Route::Printers => view! { <crate::overview::Overview /> }.into_any(),
        Route::Page(page) => pages::view(page),
        Route::Print(id) => view! { <PrintPage id /> }.into_any(),
        Route::File(path) => view! { <FilePage path /> }.into_any(),
        Route::Edit(subject) => view! { <EditorPage subject /> }.into_any(),
        Route::Setup => view! { <SetupPage /> }.into_any(),
        Route::Camera(uid) => view! { <CameraPage uid /> }.into_any(),
        #[cfg(debug_assertions)]
        Route::Parts => view! { <crate::showcase::Showcase /> }.into_any(),
        Route::Folder(_) => pages::view(Page::Files),
        Route::View(_) => pages::view(Page::Viewer),
        Route::Unknown => view! { <NoSuchPage /> }.into_any(),
    }
}
