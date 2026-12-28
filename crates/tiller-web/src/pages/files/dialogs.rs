use leptos::prelude::*;
use tiller_client::{Action, Depth, FileLayout, FilePath, FileWork, format};

use super::{Asking, FilesView, follow_the_news};
use crate::{
    controls::Controls,
    link::{Feed, Outcome, expect_link},
    parts::{
        button::{Button, Look},
        dialog::Dialog,
        icon::Icon,
        list::{List, Row},
        switch::Switch,
        text_field::TextField,
    },
    routes::{Route, Router},
};

#[component]
pub fn FileDialogs() -> impl IntoView {
    let link = expect_link();
    let controls = expect_context::<Controls>();
    let view = expect_context::<FilesView>();

    view.fetch.finish_once_let_in(link);
    view.move_once_the_folder_is_known(link, controls, expect_context());
    on_cleanup(move || {
        view.asking.try_set(None);
    });

    move || {
        let close = move |()| view.asking.set(None);

        view.asking.get().map(|asking| match asking {
            Asking::NewFolder(folder) => view! {
                <Dialog title=format!("New folder in {}", folder.title()) on_close=close>
                    <NameForm
                        beginning=String::new()
                        yes="Create"
                        action=Callback::new({
                            let folder = folder.clone();
                            move |name: String| FileWork::new_folder(folder.clone(), &name)
                        })
                    />
                </Dialog>
            }
            .into_any(),

            Asking::Rename(path) => view! {
                <Dialog title=format!("Rename {}", path.name()) on_close=close>
                    <NameForm
                        beginning=path.name().to_owned()
                        yes="Rename"
                        action=Callback::new({
                            let path = path.clone();
                            move |name: String| FileWork::rename(path.clone(), &name)
                        })
                    />
                </Dialog>
            }
            .into_any(),

            Asking::Move(items) => {
                let title = match items.as_slice() {
                    [one] => format!("Move {}", one.name()),
                    several => format!("Move {}", format::counted(several.len(), "item")),
                };

                view! {
                    <Dialog title on_close=close>
                        <MoveForm items=items.clone() />
                    </Dialog>
                }
                .into_any()
            }

            Asking::View => view! {
                <Dialog title="Columns" on_close=close>
                    <ViewForm />
                </Dialog>
            }
            .into_any(),
        })
    }
}

#[component]
fn NameForm(
    beginning: String,
    yes: &'static str,
    action: Callback<String, Action>,
) -> impl IntoView {
    let link = expect_link();
    let view = expect_context::<FilesView>();
    let controls = expect_context::<Controls>();
    let router = expect_context::<Router>();

    let name = RwSignal::new(beginning);
    let is_touched = RwSignal::new(false);
    let sent = RwSignal::new(None);
    let outcome = link.outcome(sent.into());
    let refused = link.follow(Feed::Printer, move |session| {
        session
            .offer(&action.run(name.get()))
            .reason()
            .map(ToString::to_string)
    });

    Effect::new(move |_| {
        if outcome.get() != Outcome::Done {
            return;
        }

        if let Route::File(shown) = router.route_untracked()
            && view.asking.read_untracked().as_ref() == Some(&Asking::Rename(shown.clone()))
            && let Some(renamed) = shown
                .parent()
                .and_then(|folder| folder.join(name.read_untracked().trim()))
        {
            router.go(&Route::path_to_file(&renamed));
        }

        view.asking.set(None);
    });

    let press = move |()| {
        is_touched.set(true);

        if refused.read_untracked().is_none() && outcome.get_untracked() != Outcome::Waiting {
            controls.press(&action.run(name.get_untracked()), sent);
        }
    };

    view! {
        <TextField
            label="Name"
            value=name
            problem=Signal::derive(move || is_touched.get().then(|| refused.get()).flatten())
            on_type=move |text| {
                is_touched.set(true);
                name.set(text);
            }
            on_enter=press
        />
        <div class="dialog-buttons">
            <Button label="Back" on_press=move |()| view.asking.set(None) />
            <Button
                label=yes
                look=Look::Primary
                refused
                is_busy=move || outcome.get() == Outcome::Waiting
                on_press=press
            />
        </div>
    }
}

#[component]
fn MoveForm(items: Vec<FilePath>) -> impl IntoView {
    let link = expect_link();
    let view = expect_context::<FilesView>();
    let controls = expect_context::<Controls>();

    let items = StoredValue::new(items);
    let from = items
        .with_value(|items| items.first().and_then(FilePath::parent))
        .unwrap_or_default();
    let place = RwSignal::new(from);
    let news = follow_the_news(link);

    Effect::new(move |_| link.look_into_folder(&place.read(), Depth::Here));

    let folders = Memo::new(move |_| {
        news.get();
        link.read(|session| {
            session
                .files()
                .folders_in(&place.read(), view.layout.read().shows_hidden)
                .iter()
                .map(|item| item.path.clone())
                .filter(|path| items.with_value(|items| !items.contains(path)))
                .collect::<Vec<_>>()
        })
    });
    let is_known = Memo::new(move |_| {
        news.get();
        link.read(|session| session.files().is_known(&place.read()))
    });

    let action = move || FileWork::move_to(items.get_value(), place.get());
    let refused = link.follow(Feed::Printer, move |session| {
        session.offer(&action()).reason().map(ToString::to_string)
    });

    let above = move || {
        place.read().parent().map(|parent| {
            let title = format!("Up to {}", parent.title());

            view! {
                <Row
                    title
                    icon=Icon::Up
                    on_press=move |()| place.set(parent.clone())
                />
            }
        })
    };
    let below = move || {
        folders
            .get()
            .into_iter()
            .map(|folder| {
                view! {
                    <Row
                        title=folder.title()
                        icon=Icon::Files
                        on_press=move |()| place.set(folder.clone())
                    />
                }
            })
            .collect_view()
    };
    let words = move || match (is_known.get(), folders.read().is_empty()) {
        (false, _) => "Reading the folder",
        (true, true) => "No folders in here",
        (true, false) => "",
    };

    view! {
        <p>"Into " <b>{move || place.read().title()}</b></p>
        <div class="move-folders">
            <List label="Folders">{above} {below}</List>
            <p class="quiet">{words}</p>
        </div>
        <div class="dialog-buttons">
            <Button label="Back" on_press=move |()| view.asking.set(None) />
            <Button
                label="Move here"
                look=Look::Primary
                refused
                on_press=move |()| {
                    let action = untrack(action);
                    view.asking.set(None);
                    view.press(&action, controls);
                }
            />
        </div>
    }
}

#[component]
fn ViewForm() -> impl IntoView {
    let view = expect_context::<FilesView>();
    let router = expect_context::<Router>();
    let layout = view.layout;
    let folder = router.route_untracked().open_folder().unwrap_or_default();

    let columns = FileLayout::choosable_in(&folder)
        .into_iter()
        .map(|column| {
            view! {
                <Switch
                    label=column.label()
                    is_on=Signal::derive(move || layout.read().columns.contains(&column))
                    on_turn=move |is_on| {
                        view.change_the_layout(|layout| layout.show(column, is_on));
                    }
                />
            }
        })
        .collect_view();

    view! {
        <div class="columns">{columns}</div>
        <Switch
            label="Show hidden files"
            is_on=Signal::derive(move || layout.read().shows_hidden)
            on_turn=move |is_on| {
                view.change_the_layout(|layout| layout.shows_hidden = is_on);
            }
        />
        <div class="dialog-buttons">
            <Button
                label="Done"
                look=Look::Primary
                on_press=move |()| view.asking.set(None)
            />
        </div>
    }
}
