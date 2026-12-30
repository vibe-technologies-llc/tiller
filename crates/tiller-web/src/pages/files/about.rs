use leptos::prelude::*;
use tiller_client::{AboutFile, Depth, FileBlank, FileDeed, FileKind, FilePath, Reach};

use super::{
    FilesView, NothingToShow, PRINTS_LOOKED_THROUGH, check::FileCheck, dialogs::FileDialogs,
    follow_the_minute, follow_the_news, go_to_folder,
};
use crate::{
    browser::{screen_pixels, seconds_east, since_the_epoch},
    controls::Controls,
    link::{Feed, Link, Outcome, expect_link},
    pages::history::Facts,
    pane::Pane,
    parts::{
        button::{Button, Look},
        long_name::LongName,
        picture::Picture,
        toned,
    },
    routes::{Route, Router},
};

const PICTURE: u32 = 240;

pub fn follow_one(
    link: Link,
    path: Signal<FilePath>,
    pixels: u32,
) -> Memo<Result<AboutFile, Option<FileBlank>>> {
    let news = follow_the_news(link);
    let printed = link.follow(Feed::Printer, |session| {
        let job = session.printer().job();

        (job.file.clone(), job.state)
    });

    Memo::new(move |_| {
        news.get();
        printed.track();
        link.read(|session| match session.files().item(&path.read()) {
            Some(item) => Ok(AboutFile::of(
                session,
                item,
                pixels,
                since_the_epoch(),
                seconds_east,
            )),
            None => Err(FileBlank::of_one(session, &path.read())),
        })
    })
}

#[component]
pub fn FilePage(path: FilePath) -> impl IntoView {
    let link = expect_link();
    let pane = expect_context::<Pane>();
    let router = expect_context::<Router>();
    let view = expect_context::<FilesView>();

    let folder = path.parent().unwrap_or_else(|| path.clone());
    let minute = follow_the_minute();
    let about = follow_one(link, Signal::stored(path.clone()), screen_pixels(PICTURE));
    let outcome = link.outcome(view.sent.into());

    link.read_files(&folder, Depth::Here);
    link.read_prints(Reach::newest(PRINTS_LOOKED_THROUGH));
    link.read_check(&path);
    view.sent.set(None);
    request_animation_frame(move || pane.take_the_focus());

    let back_to = folder.clone();

    Effect::new(move |_| {
        let is_gone = about.read().is_err();

        if is_gone && outcome.get() == Outcome::Done {
            go_to_folder(router, &back_to);
        }
    });

    let as_a_folder = Route::path_to_folder(&path);
    let is_a_folder = {
        let path = path.clone();

        link.follow(Feed::Printer, move |session| {
            session
                .files()
                .item(&path)
                .is_some_and(|item| item.kind == FileKind::Folder)
        })
    };

    Effect::new(move |_| {
        if is_a_folder.get() {
            router.go_instead(&as_a_folder);
        }
    });

    let open = Signal::stored(folder.clone());
    let file = path.clone();
    let is_there = Memo::new(move |_| about.read().is_ok());
    let inside = move || {
        minute.track();

        match about.get() {
            Ok(about) => view! { <Everything about /> }.into_any(),

            Err(blank) => view! {
                <h1>
                    <LongName name=path.name().to_owned() />
                </h1>
                {blank.map(|blank| view! { <NothingToShow blank open /> })}
            }
            .into_any(),
        }
    };

    view! {
        <a class="link back" href=Route::path_to_folder(&folder)>
            {format!("← {}", folder.title())}
        </a>
        {inside}
        <FileCheck file is_there />
        <FileDialogs />
    }
}

#[component]
fn Everything(about: AboutFile) -> impl IntoView {
    let link = expect_link();
    let view = expect_context::<FilesView>();
    let controls = expect_context::<Controls>();

    let path = StoredValue::new(about.path);
    let offered = link.follow(Feed::Printer, move |session| {
        path.with_value(|path| FileDeed::with_one(session, path))
    });
    let deeds = Memo::new(move |_| {
        offered
            .read()
            .iter()
            .map(|one| one.deed)
            .collect::<Vec<_>>()
    });

    let button = move |deed: FileDeed| {
        let refused = Signal::derive(move || {
            offered
                .read()
                .iter()
                .find(|one| one.deed == deed)
                .and_then(|one| one.refused.clone())
        });
        let look = match deed {
            FileDeed::Print => Look::Primary,
            FileDeed::Delete => Look::Danger,
            _ => Look::Plain,
        };

        view! {
            <Button
                label=deed.label()
                icon=deed.icon()
                look
                refused
                on_press=move |()| view.does(deed, &[path.get_value()], link, controls)
            />
        }
    };
    let last_print = about.last_print.map(|id| {
        view! {
            <a class="link" href=Route::path_to_print(&id)>
                "The last print of it"
            </a>
        }
    });
    let sections = about
        .sections
        .into_iter()
        .map(|section| view! { <Facts section /> })
        .collect_view();
    let headline = (!about.headline.is_empty()).then(|| {
        view! {
            <p class="state" data-tone=toned(about.tone)>
                {about.headline}
            </p>
        }
    });
    let has_no_picture = about.printing.is_none();
    let picture = about.printing.map(|_| {
        view! {
            <div class="past-big-picture">
                <Picture path=about.picture />
            </div>
        }
    });

    view! {
        <header class="past-head" data-without-a-picture=has_no_picture>
            {picture}
            <div class="past-about">
                <p class="quiet">{about.folder}</p>
                <h1>
                    <LongName name=about.name />
                </h1>
                {headline}
                {last_print}
                <div class="past-buttons">
                    <For each=move || deeds.get() key=|deed| *deed children=button />
                </div>
            </div>
        </header>
        <div class="past-sections">{sections}</div>
    }
}
