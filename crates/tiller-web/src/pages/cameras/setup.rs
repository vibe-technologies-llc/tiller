use leptos::prelude::*;
use tiller_client::{Action, CameraFold, CameraSetting, CameraSetup, Page, Topic};

use super::{NothingToShow, eyes::Eyes, knob::KnobLine, tile::CameraFace};
use crate::{
    controls::ActionButton,
    link::{Feed, Link, Sent, expect_link},
    parts::{
        button::{Button, Look},
        card::Card,
    },
    routes::Route,
};

type Lines = Memo<Vec<CameraSetting>>;

pub fn follow_the_setup(link: Link) -> Memo<Option<CameraSetup>> {
    link.follow(Feed::Topic(Topic::Cameras), CameraSetup::of)
}

#[component]
pub fn CameraPage(uid: String) -> impl IntoView {
    let link = expect_link();
    let setup = follow_the_setup(link);
    let is_there = Memo::new(move |_| setup.read().is_some());
    let blank = link.follow(Feed::Printer, CameraSetup::blank);
    let title = move || setup.with(|setup| setup.as_ref().map(|setup| setup.title.clone()));

    link.set_up_a_camera(&uid);
    on_cleanup(move || link.leave_the_camera_settings());

    let uid = StoredValue::new(uid);

    view! {
        <a class="link back" href=Route::path_to(Page::Cameras)>
            {CameraSetup::BACK}
        </a>
        <h1>{move || title().unwrap_or_else(|| Page::Cameras.title().to_owned())}</h1>
        <Show
            when=move || is_there.get()
            fallback=move || {
                move || view! { <NothingToShow blank=blank.get() /> }
            }
        >
            <div class="camera-desk">
                <Seen uid=uid.get_value() setup />
                <Knobs uid=uid.get_value() setup />
            </div>
        </Show>
    }
}

#[component]
fn Seen(uid: String, setup: Memo<Option<CameraSetup>>) -> impl IntoView {
    let camera = expect_context::<Eyes>().follow(uid, expect_link());
    let news = Memo::new(move |_| {
        setup.with(|setup| setup.as_ref().map_or_default(|setup| setup.news.clone()))
    });
    let is_changed =
        Memo::new(move |_| setup.with(|setup| setup.as_ref().is_some_and(|now| now.is_changed)));

    view! {
        <div class="camera-desk-picture">
            <section class="card" aria-label=CameraSetup::PICTURE>
                <div class="card-body">
                    <CameraFace camera />
                    <div class="camera-news" data-changed=is_changed>
                        <p role="status">{news}</p>
                        <div class="cluster">
                            <ActionButton
                                action=Signal::stored(CameraSetup::keep())
                                look=Signal::derive(move || {
                                    if is_changed.get() { Look::Primary } else { Look::Plain }
                                })
                            />
                            <ActionButton action=Signal::stored(CameraSetup::take_back()) />
                        </div>
                    </div>
                </div>
            </section>
        </div>
    }
}

#[component]
fn Knobs(uid: String, setup: Memo<Option<CameraSetup>>) -> impl IntoView {
    let link = expect_link();
    let eyes = expect_context::<Eyes>();

    let first = Memo::new(move |_| {
        setup.with(|setup| setup.as_ref().map_or_default(|setup| setup.first.clone()))
    });
    let folds =
        Memo::new(move |_| setup.with(|setup| setup.as_ref().map_or(0, |now| now.folds.len())));
    let deeds = Memo::new(move |_| {
        setup.with(|setup| {
            setup
                .as_ref()
                .map(|setup| (setup.switch.clone(), setup.remove.clone()))
        })
    });

    let change = Callback::new(move |action: Action| {
        eyes.try_the_video_again(&uid);
        link.press(&action)
    });

    let fold = move |at: usize| {
        let fold = Memo::new(move |_| setup.with(|setup| setup.as_ref()?.folds.get(at).cloned()));

        view! { <Fold fold on_change=change /> }
    };

    view! {
        <Card title=CameraSetup::SETTINGS>
            <KnobLines lines=first on_change=change />
            {move || (0..folds.get()).map(fold).collect_view()}
            <div class="cluster camera-deeds">
                {move || {
                    deeds.get().map(|(switch, remove)| view! {
                        <ActionButton action=Signal::stored(switch) />
                        <ActionButton action=Signal::stored(remove) look=Look::Danger />
                    })
                }}
            </div>
        </Card>
    }
}

#[component]
fn Fold(
    fold: Memo<Option<CameraFold>>,
    on_change: Callback<Action, Option<Sent>>,
) -> impl IntoView {
    let link = expect_link();
    let is_open = RwSignal::new(false);

    let title = move || fold.with(|fold| fold.as_ref().map_or("", |fold| fold.title));
    let words =
        Memo::new(move |_| fold.with(|fold| fold.as_ref().map_or_default(|now| now.words.clone())));
    let lines = Memo::new(move |_| {
        fold.with(|fold| fold.as_ref().map_or_default(|now| now.settings.clone()))
    });
    let deed = Memo::new(move |_| fold.with(|fold| fold.as_ref()?.deed.clone()));
    let has_encoders = Memo::new(move |_| {
        fold.with(|fold| {
            fold.as_ref()
                .is_some_and(CameraFold::can_try_the_encoders_again)
        })
    });

    view! {
        <div class="timelapse-fold">
            <Button
                label=Signal::derive(move || title().to_owned())
                look=Look::Bare
                expanded=move || Some(is_open.get())
                on_press=move |()| is_open.update(|is_open| *is_open = !*is_open)
            />
            <Show when=move || is_open.get()>
                <div class="timelapse-lines">
                    {move || {
                        words
                            .get()
                            .into_iter()
                            .map(|words| view! { <p class="quiet">{words}</p> })
                            .collect_view()
                    }}
                    <KnobLines lines on_change />
                    {move || {
                        deed.get().map(|(label, action)| view! {
                            <div class="cluster">
                                <Button
                                    label
                                    on_press=move |()| {
                                        on_change.run(action.clone());
                                    }
                                />
                            </div>
                        })
                    }}
                    <Show when=move || has_encoders.get()>
                        <div class="cluster">
                            <Button
                                label=CameraSetup::TRY_ENCODERS
                                look=Look::Bare
                                on_press=move |()| link.try_the_encoders_again()
                            />
                        </div>
                    </Show>
                </div>
            </Show>
        </div>
    }
}

#[component]
fn KnobLines(lines: Lines, on_change: Callback<Action, Option<Sent>>) -> impl IntoView {
    let keys = move || {
        lines.with(|lines| {
            lines
                .iter()
                .map(|setting| setting.key.clone())
                .collect::<Vec<_>>()
        })
    };

    let line = move |key: String| {
        let setting = Memo::new(move |last: Option<&Option<CameraSetting>>| {
            lines
                .with(|lines| lines.iter().find(|setting| setting.key == key).cloned())
                .or_else(|| last.cloned().flatten())
        });

        view! { <KnobLine setting on_change /> }
    };

    view! { <For each=keys key=Clone::clone children=line /> }
}
