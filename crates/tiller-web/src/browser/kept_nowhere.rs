use tiller_client::FileLayout;

pub fn layout_as_kept() -> FileLayout {
    FileLayout::default()
}

pub fn keep_the_layout(_: &FileLayout) {}
