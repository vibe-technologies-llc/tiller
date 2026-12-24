use tiller_client::{FileLayout, Look};

pub fn layout_as_kept() -> FileLayout {
    FileLayout::default()
}

pub fn keep_the_layout(_: &FileLayout) {}

pub fn look_as_kept() -> Look {
    Look::default()
}

pub fn keep_the_look(_: &Look) {}
