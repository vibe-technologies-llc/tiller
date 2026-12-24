use leptos::prelude::window;
use tiller_client::FileLayout;
use web_sys::Storage;

const FILE_LAYOUT: &str = "tiller-files";

pub fn layout_as_kept() -> FileLayout {
    kept_for_good()
        .and_then(|kept| kept.get_item(FILE_LAYOUT).ok().flatten())
        .map_or_else(FileLayout::default, |text| FileLayout::read(&text))
}

pub fn keep_the_layout(layout: &FileLayout) {
    if let Some(kept) = kept_for_good() {
        let _a_browser_may_keep_nothing = kept.set_item(FILE_LAYOUT, &layout.written());
    }
}

fn kept_for_good() -> Option<Storage> {
    window().local_storage().ok().flatten()
}
