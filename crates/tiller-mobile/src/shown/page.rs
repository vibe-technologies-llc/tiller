use tiller_client::Page;

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownPage {
    pub slug: String,
    pub title: String,
}

#[uniffi::export]
pub fn pages() -> Vec<ShownPage> {
    Page::ALL
        .into_iter()
        .filter(|page| *page != Page::Lights)
        .map(|page| ShownPage {
            slug: page.slug().to_owned(),
            title: page.title().to_owned(),
        })
        .collect()
}
