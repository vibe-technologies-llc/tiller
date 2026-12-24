use leptos::{ev, prelude::*};
use tiller_client::{FilePath, Uploads};
use wasm_bindgen::JsCast as _;
use web_sys::{DataTransferItem, DragEvent, File};

use super::{follow_the_news, sending::UploadDesk};
use crate::{
    browser::Parcel,
    link::expect_link,
    parts::icon::{Glyph, Icon},
};

const FILES: &str = "Files";

enum Dropped {
    Folder(String),
    File(File),
}

fn brings_files(event: &DragEvent) -> bool {
    event
        .data_transfer()
        .is_some_and(|brought| brought.types().iter().any(|kind| kind == FILES))
}

fn what_was_dropped(event: &DragEvent) -> Vec<Dropped> {
    let Some(items) = event.data_transfer().map(|brought| brought.items()) else {
        return Vec::new();
    };

    (0..items.length())
        .filter_map(|index| items.get(index))
        .filter_map(|item| understand(&item))
        .collect()
}

fn understand(item: &DataTransferItem) -> Option<Dropped> {
    let folder = item
        .webkit_get_as_entry()
        .ok()
        .flatten()
        .filter(web_sys::FileSystemEntry::is_directory);

    match folder {
        Some(folder) => Some(Dropped::Folder(folder.name())),
        None => item.get_as_file().ok().flatten().map(Dropped::File),
    }
}

#[component]
pub fn DropPlace(#[prop(into)] open: Signal<FilePath>) -> impl IntoView {
    let link = expect_link();
    let desk = expect_context::<UploadDesk>();
    let news = follow_the_news(link);
    let depth = RwSignal::new(0_i32);

    let invitation = Memo::new(move |_| {
        news.get();
        link.read(|session| Uploads::invitation(session, &open.read()))
    });
    let is_refused = Memo::new(move |_| {
        news.get();
        link.read(|session| session.refuses_files_in(&open.read()).is_some())
    });

    let listeners = [
        window_event_listener_untyped("dragenter", move |event| {
            if event.dyn_ref().is_some_and(brings_files) {
                event.prevent_default();
                depth.update(|depth| *depth += 1);
            }
        }),
        window_event_listener_untyped("dragleave", move |event| {
            if event.dyn_ref().is_some_and(brings_files) {
                depth.update(|depth| *depth = (*depth - 1).max(0));
            }
        }),
        window_event_listener_untyped("dragover", move |event| {
            if event.dyn_ref().is_some_and(brings_files) {
                event.prevent_default();
            }
        }),
    ];
    let drop = window_event_listener(ev::drop, move |event| {
        if !brings_files(&event) {
            return;
        }

        event.prevent_default();
        depth.set(0);

        if is_refused.get_untracked() {
            return;
        }

        let folder = open.get_untracked();
        let mut parcels = Vec::new();

        for dropped in what_was_dropped(&event) {
            match dropped {
                Dropped::Folder(name) => desk.refuse_a_folder(&folder, &name),
                Dropped::File(file) => parcels.push(Parcel::from(file)),
            }
        }

        desk.take(&folder, parcels);
    });

    on_cleanup(move || {
        for listener in listeners {
            listener.remove();
        }

        drop.remove();
    });

    view! {
        <Show when=move || { depth.get() > 0 }>
            <div class="drop-place" data-refused=is_refused>
                <Glyph icon=Icon::Upload />
                <p>{invitation}</p>
            </div>
        </Show>
    }
}
