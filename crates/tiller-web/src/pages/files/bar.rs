use leptos::{ev::DragEvent, prelude::*};
use tiller_client::{
    FileColumn, FileDeed, FileLayout, FileOrder, FilePath, FoundFiles, Topic, format,
};

use super::{Asking, FilesView, UploadDesk, follow_the_news, go_to_folder};
use crate::{
    controls::Controls,
    link::{Feed, expect_link},
    parts::{
        button::{Button, IconButton, Look},
        choice::Choice,
        icon::{Glyph, Icon},
        menu::{Menu, MenuDeed, MenuItem},
    },
    routes::{Route, Router},
};

#[component]
pub fn Roots(open: Memo<FilePath>) -> impl IntoView {
    let link = expect_link();
    let router = expect_context::<Router>();
    let roots = link.follow(Feed::Topic(Topic::Files), |session| {
        session
            .files()
            .roots()
            .map(str::to_owned)
            .collect::<Vec<_>>()
    });

    move || {
        let known = roots.get();
        let names = known
            .iter()
            .map(|root| FilePath::root_title(root))
            .collect();
        let place = known.clone();

        (!known.is_empty()).then(|| {
            view! {
                <div class="roots">
                    <Choice
                        label="Place"
                        names
                        chosen=Signal::derive(move || {
                            place
                                .iter()
                                .position(|root| root == open.read().root())
                                .unwrap_or(usize::MAX)
                        })
                        on_choose=move |index: usize| {
                            if let Some(root) = known.get(index).and_then(|root| FilePath::parse(root)) {
                                go_to_folder(router, &root);
                            }
                        }
                        is_segmented=true
                    />
                </div>
            }
        })
    }
}

#[component]
pub fn Crumbs(open: Memo<FilePath>, words: Memo<String>) -> impl IntoView {
    let link = expect_link();
    let view = expect_context::<FilesView>();
    let free = link.follow(Feed::Topic(Topic::Files), |session| {
        session.files().free_space().map(format::size)
    });

    let crumbs = move || {
        let way = open.get().way_here();
        let last = way.len() - 1;

        way.into_iter()
            .enumerate()
            .map(|(index, folder)| {
                let title = folder.title();
                let href = Route::path_to_folder(&folder);
                let is_over = RwSignal::new(false);

                let take = move |event: DragEvent| {
                    event.prevent_default();
                    is_over.set(false);
                    view.drop_into(&folder, link);
                };

                view! {
                    <li>
                        <a
                            class="crumb"
                            href=href
                            draggable="false"
                            aria-current=(index == last).then_some("page")
                            data-over=is_over
                            on:dragover=move |event| {
                                if !view.dragged.read_untracked().is_empty() {
                                    event.prevent_default();
                                    is_over.set(true);
                                }
                            }
                            on:dragleave=move |_| is_over.set(false)
                            on:drop=take
                        >
                            {title}
                        </a>
                    </li>
                }
            })
            .collect_view()
    };

    view! {
        <div class="files-place">
            <nav aria-label="Folders">
                <ol class="crumbs">{crumbs}</ol>
            </nav>
            <p class="files-count" role="status">
                {words}
            </p>
            <p class="files-free">
                {move || free.get().map(|free| format!("{free} free"))}
            </p>
        </div>
    }
}

#[component]
pub fn Toolbar(open: Memo<FilePath>, found: Memo<FoundFiles>) -> impl IntoView {
    let view = expect_context::<FilesView>();
    let has_chosen = Memo::new(move |_| !view.selection.read().is_empty());

    view! {
        <div class="files-tools">
            <Show
                when=move || has_chosen.get()
                fallback=move || view! { <Tools open /> }
            >
                <ChosenTools found />
            </Show>
        </div>
    }
}

#[component]
fn Tools(open: Memo<FilePath>) -> impl IntoView {
    let link = expect_link();
    let view = expect_context::<FilesView>();
    let desk = expect_context::<UploadDesk>();
    let (search, layout) = (view.search, view.layout);

    let news = follow_the_news(link);
    let refused = Memo::new(move |_| {
        news.get();
        link.read(|session| {
            session
                .refuses_files_in(&open.read())
                .map(|reason| reason.to_string())
        })
    });

    let choices = move || -> Vec<Option<FileColumn>> {
        std::iter::once(None)
            .chain(FileLayout::choosable_in(&open.get()).into_iter().map(Some))
            .collect()
    };
    let order = Memo::new(move |_| layout.read().order_in(&open.read()));
    let orders = move || {
        let order = order.get();

        choices()
            .into_iter()
            .enumerate()
            .map(|(index, by)| MenuItem {
                label: if by == order.by {
                    format!(
                        "{}, {}",
                        FileOrder::label(by),
                        order.way_label().to_lowercase()
                    )
                } else {
                    FileOrder::label(by).to_owned()
                },
                icon: None,
                does: MenuDeed::Choose(index),
                is_current: by == order.by,
                refused: None,
            })
            .collect::<Vec<_>>()
    };

    view! {
        <div class="filters" role="search">
            <input
                class="search"
                type="search"
                aria-label="Search by name in this folder and below"
                placeholder="Search"
                autocomplete="off"
                spellcheck="false"
                prop:value=move || search.read().text.clone()
                on:input=move |event| {
                    let text = event_target_value(&event);
                    search.update(|search| search.text = text);
                }
            />
            <Menu
                label="Order"
                class="button"
                items=Signal::derive(orders)
                on_choose=move |index: usize| {
                    let by = choices().get(index).copied().flatten();
                    view.change_the_layout(|layout| layout.sort_by(&open.read_untracked(), by));
                }
            >
                <span>{move || FileOrder::label(order.get().by)}</span>
                <Glyph icon=Icon::Down />
            </Menu>
            <div class="filters-end">
                <IconButton
                    label="Columns"
                    icon=Icon::Settings
                    on_press=move |()| view.asking.set(Some(Asking::View))
                />
                <IconButton
                    label="New folder"
                    icon=Icon::NewFolder
                    refused
                    on_press=move |()| {
                        view.asking.set(Some(Asking::NewFolder(open.get_untracked())));
                    }
                />
                <Button
                    label="Upload"
                    look=Look::Primary
                    icon=Icon::Upload
                    refused
                    on_press=move |()| desk.choose(&open.read_untracked())
                />
            </div>
        </div>
    }
}

#[component]
fn ChosenTools(found: Memo<FoundFiles>) -> impl IntoView {
    let link = expect_link();
    let view = expect_context::<FilesView>();
    let controls = expect_context::<Controls>();
    let selection = view.selection;

    let offered = link.follow(Feed::Printer, move |session| {
        FileDeed::with_several(session, &selection.read().targets())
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
        let look = if deed == FileDeed::Delete {
            Look::Danger
        } else {
            Look::Plain
        };

        view! {
            <Button
                label=deed.label()
                icon=deed.icon()
                look
                refused
                on_press=move |()| {
                    view.does(deed, &selection.read_untracked().targets(), link, controls);
                }
            />
        }
    };

    view! {
        <div class="filters chosen-tools" role="toolbar" aria-label="What is selected">
            <label class="choose-all">
                <input
                    type="checkbox"
                    aria-label="Select everything shown"
                    prop:checked=move || selection.read().has_all(&found.read().items)
                    on:change=move |event| {
                        let is_all = event_target_checked(&event);
                        selection
                            .update(|selection| {
                                if is_all {
                                    selection.choose_all(&found.read_untracked().items);
                                } else {
                                    selection.clear();
                                }
                            });
                    }
                />
                <span role="status">{move || selection.read().words()}</span>
            </label>
            <div class="filters-end">
                <For each=move || deeds.get() key=|deed| *deed children=button />
                <IconButton
                    label="Select nothing"
                    icon=Icon::Close
                    on_press=move |()| {
                        selection.update(tiller_client::Selection::clear);
                    }
                />
            </div>
        </div>
    }
}
