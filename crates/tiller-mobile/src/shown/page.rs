use tiller_client::Page;

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownPage {
    pub slug: String,
    pub title: String,
}

impl ShownPage {
    pub(crate) fn of(page: Page) -> Self {
        Self {
            slug: page.slug().to_owned(),
            title: page.title().to_owned(),
        }
    }
}

#[uniffi::export]
pub fn pages() -> Vec<ShownPage> {
    Page::ALL.into_iter().map(ShownPage::of).collect()
}
