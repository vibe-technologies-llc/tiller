use leptos::{ev::DragEvent, prelude::*};
use tiller_client::{DropWords, FilePath, Icon};
use web_sys::{DataTransferItem, File};

use super::{Held, InHand, label::Verdict};
use crate::{
    browser::Parcel,
    link::expect_link,
    pages::UploadDesk,
    parts::{dialog::PAGE_ID, icon::Glyph},
};

const FILES: &str = "Files";

enum Dropped {
    Folder(String),
    File(File),
}

pub fn brings_files(event: &DragEvent) -> bool {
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

pub fn upload(event: &DragEvent, folder: &FilePath, desk: UploadDesk) {
    let mut parcels = Vec::new();

    for dropped in what_was_dropped(event) {
        match dropped {
            Dropped::Folder(name) => desk.refuse_a_folder(folder, &name),
            Dropped::File(file) => parcels.push(Parcel::from(file)),
        }
    }

    desk.take(folder, parcels);
}

#[component]
pub fn ArrivalsPlace() -> impl IntoView {
    let link = expect_link();
    let in_hand = expect_context::<InHand>();

    let shown = Memo::new(move |_| {
        let folder = in_hand.page.get()?;

        in_hand.hand.with(|hand| {
            if hand.held() != Some(&Held::Arrivals) {
                return None;
            }

            let here = link.read(|session| DropWords::uploading(session, None, &folder));
            let is_aimed_at = matches!(hand.mark_of_the_page(), Some(true));
            let says = hand.says().cloned().unwrap_or_else(|| here.clone());

            Some((here.is_refused, says, is_aimed_at, hand.is_about_to_open()))
        })
    });

    move || {
        shown.get().map(|(is_refused, says, is_aimed_at, opens)| {
            let is_refused_here = says.is_refused;
            let icon = if is_refused_here {
                Icon::Warning
            } else {
                Icon::Upload
            };

            view! {
                <div
                    class="drop-place"
                    aria-hidden="true"
                    style=over_the_page()
                    data-refused=is_refused
                    data-aimed=is_aimed_at
                >
                    <div class="drop-card" data-refused=is_refused_here>
                        <span class="drop-face">
                            <Glyph icon />
                        </span>
                        <Verdict says opens />
                    </div>
                </div>
            }
        })
    }
}

fn over_the_page() -> String {
    document()
        .get_element_by_id(PAGE_ID)
        .map_or_default(|page| {
            let edge = page.get_bounding_client_rect();

            format!(
                "left:{}px;top:{}px;width:{}px;height:{}px",
                edge.left() + 12.0,
                edge.top(),
                edge.width() - 24.0,
                edge.height() - 12.0
            )
        })
}
