mod canvas;
mod desk;
mod layers;
mod legend;
mod nothing;
mod studio;

use leptos::prelude::*;
use tiller_client::{
    Depth, FilePath, Page, Session, ShownViewer, Topic, Viewer, ViewerBlank, ViewerCamera,
    ViewerFace, ViewerStep,
};

use self::nothing::Offered;
pub use self::{
    canvas::ViewerCanvas, desk::ViewerDesk, layers::LayerControls, legend::LegendList,
    nothing::NothingOpen,
};
use crate::{
    browser::since_the_epoch,
    link::{Feed, Link, expect_link},
    pages::dashboard::OldTag,
    parts::{
        button::{Button, IconButton, Look},
        card::Card,
        choice::Choice,
        icon::Icon,
    },
    routes::{Route, Router},
};

#[derive(Clone, Copy)]
pub struct Seen {
    pub link: Link,
    pub viewer: RwSignal<Viewer>,
}

impl Seen {
    pub fn follow<T>(self, look: impl Fn(&Session, &Viewer) -> T + Send + Sync + 'static) -> Memo<T>
    where
        T: PartialEq + Send + Sync + 'static,
    {
        self.link.follow(Feed::Printer, move |session| {
            let mut viewer = self.viewer.get();

            viewer.hear(session);
            look(session, &viewer)
        })
    }

    pub fn change(self, change: impl FnOnce(&mut Viewer)) {
        self.link.read(|session| {
            self.viewer.update(|viewer| {
                viewer.hear(session);
                change(viewer);
            });
        });
    }
}

pub fn follow_the_shown(seen: Seen) -> Memo<Option<ShownViewer>> {
    seen.follow(ShownViewer::of)
}

pub fn follow_the_blank(seen: Seen) -> Memo<Option<ViewerBlank>> {
    let files = seen.link.follow(Feed::Topic(Topic::Files), |session| {
        session.files().revision()
    });
    let blank = seen.follow(|session, viewer| ViewerBlank::of(session, viewer, since_the_epoch()));

    Memo::new(move |_| {
        files.track();
        blank.get()
    })
}

#[component]
pub fn ViewerPage() -> impl IntoView {
    let link = expect_link();
    let router = expect_context::<Router>();
    let desk = expect_context::<ViewerDesk>();

    let seen = Seen {
        link,
        viewer: desk.viewer(),
    };

    let named = Memo::new(move |_| match router.route() {
        Route::View(path) => Some(path),
        _ => None,
    });

    Effect::new(move |_| {
        let path = named.get();

        if let Some(folder) = path.as_ref().and_then(FilePath::parent) {
            link.read_files(&folder, Depth::Here);
        }

        if seen.viewer.read_untracked().named() != path.as_ref() {
            seen.viewer.update(|viewer| {
                viewer.name(path);
            });
        }
    });

    let shown = follow_the_shown(seen);
    let blank = follow_the_blank(seen);
    let is_open = Memo::new(move |_| shown.read().is_some());
    let load = Callback::new(move |path: FilePath| {
        desk.load(&path);
        router.go(&Route::path_to_view(&path));
    });

    let inside = move || {
        if is_open.get() {
            view! { <Opened seen shown on_load=load /> }.into_any()
        } else {
            let blank = Signal::derive(move || blank.get().unwrap_or_default());

            view! { <NothingOpen blank on_load=load on_call_off=move |()| desk.call_off() /> }
                .into_any()
        }
    };

    view! {
        <h1>{Page::Viewer.title()}</h1>
        {inside}
    }
}

#[component]
fn Opened(
    seen: Seen,
    shown: Memo<Option<ShownViewer>>,
    on_load: Callback<FilePath>,
) -> impl IntoView {
    let is_old = seen.link.is_old();
    let read = move |look: fn(&ShownViewer) -> String| {
        Memo::new(move |_| shown.read().as_ref().map_or_default(look))
    };

    let name = read(|shown| shown.name.clone());
    let folder = read(|shown| shown.folder.clone());
    let in_words = read(|shown| shown.in_words.clone());
    let keys = read(|shown| shown.keys.to_owned());
    let notes = Memo::new(move |_| {
        shown
            .read()
            .as_ref()
            .map_or_default(|shown| shown.notes.clone())
    });
    let offers = Memo::new(move |_| {
        shown
            .read()
            .as_ref()
            .map_or_default(|shown| shown.offers.clone())
    });

    view! {
        <div class="viewer">
            <Card title=name tools=move || view! { <OldTag is_old /> }>
                <Show when=move || !folder.read().is_empty()>
                    <p class="quiet">{folder}</p>
                </Show>
                <Faces seen />
                <ViewerCanvas seen in_words keys />
                <LayerControls seen shown />
                {move || {
                    notes.get().into_iter().map(|note| view! { <p class="viewer-note">{note}</p> }).collect_view()
                }}
                <Show when=move || !offers.read().is_empty()>
                    <div class="cluster">
                        {move || {
                            offers
                                .get()
                                .into_iter()
                                .map(|offer| view! { <Offered offer look=Look::Plain on_load /> })
                                .collect_view()
                        }}
                    </div>
                </Show>
            </Card>
            <Card title=Viewer::COLOURS>
                <LegendList seen shown />
            </Card>
            <p class="unseen" aria-live="polite">
                {move || seen.viewer.read().camera().turn().in_words()}
            </p>
        </div>
    }
}

#[component]
pub fn Faces(seen: Seen) -> impl IntoView {
    let face = Memo::new(move |_| {
        let face = seen.viewer.read().camera().face;

        ViewerFace::ALL
            .into_iter()
            .position(|known| known == face)
            .unwrap_or_default()
    });
    let is_moved = Memo::new(move |_| {
        let camera = seen.viewer.read().camera();

        camera != camera.turned_back()
    });

    let steps = [
        (ViewerCamera::FARTHER, Icon::Minus, ViewerStep::Farther),
        (ViewerCamera::CLOSER, Icon::Plus, ViewerStep::Closer),
    ]
    .map(|(label, icon, step)| {
        view! { <IconButton label icon on_press=move |()| seen.change(|viewer| viewer.step(step)) /> }
    })
    .collect_view();

    view! {
        <div class="viewer-faces">
            <Choice
                label=ViewerFace::LABEL
                names=ViewerFace::NAMES.map(str::to_owned).to_vec()
                chosen=face
                on_choose=move |index: usize| {
                    seen.change(|viewer| viewer.look_from(ViewerCamera::on(ViewerFace::ALL[index])));
                }
                is_segmented=true
            />
            <div class="cluster surface-turns">
                <Show when=move || is_moved.get()>
                    <Button
                        label=ViewerCamera::WHOLE
                        look=Look::Bare
                        on_press=move |()| seen.change(|viewer| viewer.step(ViewerStep::Whole))
                    />
                </Show>
                {steps}
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests;
